//! Two small desktop controls. Ask Windows about the foreground input
//! context only. No key events, text, or clipboard contents are needed.
use crate::util::text;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME, LOCALE_SLOCALIZEDDISPLAYNAME};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Explorer owns the window group and the restoration order. Called from
/// a COM-initialized worker so a busy Explorer cannot stall the UI.
pub fn toggle() -> windows::core::Result<()> {
    unsafe {
        let shell: IShellDispatch4 = CoCreateInstance(&Shell, None, CLSCTX_ALL)?;
        shell.ToggleDesktop()
    }
}

fn input_window() -> Option<(HWND, HKL)> {
    unsafe {
        let front = GetForegroundWindow();
        if front.is_invalid() {
            return None;
        }
        let thread = GetWindowThreadProcessId(front, None);
        if thread == 0 {
            return None;
        }
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let focus = if GetGUIThreadInfo(thread, &mut info).is_ok() && !info.hwndFocus.is_invalid() { info.hwndFocus } else { front };
        let owner = GetWindowThreadProcessId(focus, None);
        if owner == 0 {
            return None;
        }
        let hkl = GetKeyboardLayout(owner);
        (!hkl.0.is_null()).then_some((focus, hkl))
    }
}
fn locale(lang: u32, field: u32) -> String {
    let mut buffer = [0; 160];
    if unsafe { GetLocaleInfoW(lang, field, Some(&mut buffer)) } > 1 {
        text(&buffer)
    } else {
        String::new()
    }
}
fn label(lang: u32) -> (String, String) {
    let mut code = locale(lang, LOCALE_SISO639LANGNAME).to_ascii_uppercase();
    if !(2..=3).contains(&code.len()) || !code.bytes().all(|c| c.is_ascii_uppercase()) {
        code = match lang & 0x3ff {
            0x19 => "RU",
            0x09 => "EN",
            0x15 => "PL",
            _ => "–",
        }
        .into();
    }
    let full = locale(lang, LOCALE_SLOCALIZEDDISPLAYNAME);
    let name = if full.is_empty() { code.clone() } else { full };
    (code, name)
}
#[derive(Default)]
pub struct InputLayout {
    last: usize,
    pub code: String,
    pub name: String,
}
impl InputLayout {
    /// A temporary null foreground during activation shouldn't flash a dash.
    pub fn refresh(&mut self) -> bool {
        let Some((_, hkl)) = input_window() else {
            return false;
        };
        let key = hkl.0 as usize;
        if key == self.last {
            return false;
        }
        self.last = key;
        (self.code, self.name) = label((key & 0xffff) as u32);
        true
    }
}
fn next<T: Copy + PartialEq>(current: T, list: &[T]) -> Option<T> {
    let pos = list.iter().position(|k| *k == current)?;
    list.iter().cycle().skip(pos + 1).take(list.len()).find(|k| **k != current).copied()
}
/// Request a change in the focused control, without injecting a shortcut.
/// A program may decline this message. Only display the layout Windows reports.
pub fn cycle() -> bool {
    let Some((focus, hkl)) = input_window() else { return false };
    unsafe {
        let count = GetKeyboardLayoutList(None);
        if !(2..=1024).contains(&count) {
            return false;
        }
        let mut layouts = vec![HKL::default(); count as usize];
        let n = GetKeyboardLayoutList(Some(&mut layouts));
        if n < 2 || n > count {
            return false;
        }
        let Some(target) = next(hkl, &layouts[..n as usize]) else { return false };
        if input_window() != Some((focus, hkl)) {
            return false;
        }
        PostMessageW(Some(focus), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(target.0 as isize)).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_codes_are_language_not_country() {
        for (locale_id, code) in [(0x0419, "RU"), (0x0409, "EN"), (0x0809, "EN"), (0x0415, "PL"), (0x0407, "DE")] {
            assert_eq!(label(locale_id).0, code);
        }
    }
    #[test]
    fn cycles_only_installed_layouts() {
        assert_eq!(next(3, &[1, 2, 3]), Some(1));
        assert_eq!(next(1, &[1, 1, 2]), Some(2));
        for v in [&[][..], &[1], &[2, 3], &[1, 1]] {
            assert_eq!(next(1, v), None);
        }
    }
}
