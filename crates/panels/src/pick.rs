//! Picking a file, and picking a colour from the screen.
use crate::jobs::{Link, Msg};
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use std::sync::atomic::{AtomicI64, AtomicU8, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Blocks, so call it on its own thread.
pub fn file() -> Option<String> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let name = HSTRING::from(tr("Picture"));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp") }]).ok()?;
        d.Show(None).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(smooth_platform::util::take)
    }
}

/// Where the pointer is while a colour is being picked: x above, y below.
static AT: AtomicI64 = AtomicI64::new(0);
static STATE: AtomicU8 = AtomicU8::new(IDLE);
const IDLE: u8 = 0;
const LOOKING: u8 = 1;
const TAKEN: u8 = 2;
const DROPPED: u8 = 3;

fn under(x: i32, y: i32) -> Color {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        smooth_core::color::rgb((c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff))
    }
}
fn finish(state: u8) -> LRESULT {
    STATE.store(state, SeqCst);
    unsafe { PostQuitMessage(0) };
    LRESULT(1)
}
// Reading a pixel can take a whole frame, and every movement of the mouse waits for this
// function. So it only writes down where the pointer is.
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && STATE.load(SeqCst) == LOOKING {
            let p = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            AT.store((p.x as i64) << 32 | p.y as u32 as i64, SeqCst);
            match w.0 as u32 {
                // Both the press and the release are ours, so nothing under the pointer is clicked.
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => return LRESULT(1),
                WM_LBUTTONUP => return finish(TAKEN),
                WM_RBUTTONUP => return finish(DROPPED),
                _ => {}
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
unsafe extern "system" fn keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode == VK_ESCAPE.0 as u32 {
            return finish(DROPPED);
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Follow the pointer until a click, Esc or the right button.
pub fn colour(link: &Link) {
    if STATE.compare_exchange(IDLE, LOOKING, SeqCst, SeqCst).is_err() {
        return;
    }
    let (x, y) = smooth_platform::util::cursor();
    AT.store((x as i64) << 32 | y as u32 as i64, SeqCst);
    smooth_platform::util::thread("colour hook", || unsafe {
        let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(keys), None, 0)];
        if hooks.iter().all(|h| h.is_ok()) {
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        } else {
            STATE.store(DROPPED, SeqCst);
        }
        for h in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let link = link.clone();
    smooth_platform::util::thread("colour", move || {
        let mut last = None;
        loop {
            let state = STATE.load(SeqCst);
            let at = AT.load(SeqCst);
            let (x, y) = ((at >> 32) as i32, at as i32);
            if state == DROPPED {
                link.send(Msg::Picked(None));
                break;
            }
            // What is under a resting pointer may change as well.
            let now = (under(x, y), x, y, state == TAKEN);
            if last != Some(now) {
                last = Some(now);
                link.send(Msg::Picked(last));
            }
            if state == TAKEN {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        STATE.store(IDLE, SeqCst);
    });
}

/// Only parse a bounded, local .luma document. No open-by-association or app launch.
fn transfer(path: &str, text: Option<String>) -> std::result::Result<Option<Box<smooth_core::config::Appearance>>, ()> {
    use std::{io::Read, os::windows::fs::MetadataExt};
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let file = std::path::Path::new(path);
    if !smooth_platform::util::local_path(path) || !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("luma")) {
        return Err(());
    }
    for component in file.ancestors() {
        match std::fs::symlink_metadata(component) {
            Ok(m) if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && component == file && text.is_some() => {}
            _ => return Err(()),
        }
    }
    if let Some(t) = text {
        smooth_core::store::write_atomic(file, t.as_bytes()).map_err(|_| ())?;
        return Ok(None);
    }
    let mut buffer = String::new();
    std::fs::File::open(file).map_err(|_| ())?.take(8193).read_to_string(&mut buffer).map_err(|_| ())?;
    smooth_core::config::Appearance::parse(&buffer).map(|s| Some(Box::new(s))).ok_or(())
}
fn style_file(save: bool) -> Result<Option<String>> {
    unsafe {
        let d: IFileDialog = if save { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)? } else { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
        let name = HSTRING::from(tr("Appearance file"));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.luma") }])?;
        d.SetDefaultExtension(w!("luma"))?;
        if save {
            d.SetFileName(w!("Luma.luma"))?;
        }
        d.SetOptions(d.GetOptions()? | FOS_DONTADDTORECENT | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | if save { FOS_OVERWRITEPROMPT } else { FOS_FILEMUSTEXIST })?;
        if let Err(e) = d.Show(None) {
            if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(e);
        }
        Ok(Some(smooth_platform::util::take(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?)))
    }
}
pub fn style(link: &Link, export: Option<String>) {
    let link = link.clone();
    // Give the common dialog its own STA and a full stack. Avoid changing
    // the COM apartment of a generic worker.
    let on_failure = link.clone();
    if std::thread::Builder::new()
        .name("appearance".into())
        .spawn(move || unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if init.is_err() {
                link.send(Msg::Appearance(Err(())));
                return;
            }
            let result = style_file(export.is_some());
            CoUninitialize();
            match result {
                Ok(None) => {}
                Ok(Some(path)) => link.send(Msg::Appearance(transfer(&path, export))),
                Err(_) => link.send(Msg::Appearance(Err(()))),
            }
        })
        .is_err()
    {
        on_failure.send(Msg::Appearance(Err(())));
    }
}

#[test]
fn style_files_are_bounded_and_roundtrip_on_local_drive() {
    use smooth_core::config::{Appearance, Config, Frame};
    let mut c = Config::default();
    c.bar.frame = Frame::Dock;
    let text = Appearance::export(&c).unwrap();
    let dir = std::env::temp_dir().join(format!("LumaStyle-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("Тест.LUMA");
    let path = file.to_str().unwrap();
    assert!(transfer(path, Some(text.clone())).unwrap().is_none());
    let mut copy = Config::default();
    transfer(path, None).unwrap().unwrap().apply(&mut copy);
    assert_eq!(copy.bar.frame, Frame::Dock);
    assert!(transfer(r"\\server\share\ignored.luma", None).is_err());
    assert!(transfer(r"C:\ignored.luma:other.luma", None).is_err());
    assert!(transfer(dir.join("test.exe").to_str().unwrap(), Some(text.clone())).is_err());
    assert!(!dir.join("test.exe").exists());
    std::fs::write(&file, text + &" ".repeat(8193)).unwrap();
    assert!(transfer(path, None).is_err());
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
