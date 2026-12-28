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

/// Only application identifiers already known to the dock and opaque HKLs.
/// The front is the active app. A new activation may restore at most once.
#[derive(Default)]
struct LayoutMemory {
    recent: std::collections::VecDeque<(String, usize)>,
    active: bool,
    pending: Option<(usize, std::time::Instant)>,
}
impl LayoutMemory {
    fn observe(&mut self, app: &str, layout: usize, now: std::time::Instant) -> Option<usize> {
        if let Some((_, last)) = self.recent.front_mut().filter(|(id, _)| self.active && id == app) {
            if self.pending.is_some_and(|(old, since)| old == layout && now.duration_since(since).as_millis() < 650) {
                return None;
            }
            self.pending = None;
            *last = layout;
            return None;
        }
        let entry = self.recent.iter().position(|(id, _)| id == app).and_then(|i| self.recent.remove(i)).unwrap_or_else(|| (app.to_owned(), layout));
        let wanted = (entry.1 != layout).then_some(entry.1);
        self.recent.push_front(entry);
        self.recent.truncate(64);
        self.active = true;
        self.pending = wanted.map(|_| (layout, now));
        wanted
    }
}
#[derive(Default)]
pub struct InputLayout {
    last: usize,
    memory: LayoutMemory,
    pub code: String,
    pub name: String,
}
impl InputLayout {
    pub fn forget(&mut self) {
        self.memory = LayoutMemory::default();
    }
    /// Always display the observed HKL, even if a program declines a restore.
    pub fn refresh(&mut self, app: Option<(isize, &str)>) -> bool {
        let Some((focus, hkl)) = input_window() else { return false };
        let key = hkl.0 as usize;
        if let Some((hwnd, id)) = app.filter(|(h, id)| !id.is_empty() && *h == crate::wins::foreground()) {
            if let Some(want) = self.memory.observe(id, key, std::time::Instant::now()) {
                request(focus, hkl, |list| list.iter().find(|k| k.0 as usize == want && crate::wins::foreground() == hwnd).copied());
            }
        } else {
            self.memory.active = false;
        }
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
    request(focus, hkl, |list| next(hkl, list))
}
fn request(focus: HWND, hkl: HKL, select: impl FnOnce(&[HKL]) -> Option<HKL>) -> bool {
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
        let Some(target) = select(&layouts[..n as usize]) else { return false };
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

#[test]
fn remember_is_bounded_and_restores_once() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    let mut m = LayoutMemory::default();
    assert_eq!(m.observe("writer", 1, now), None);
    assert_eq!(m.observe("writer", 2, now), None);
    assert_eq!(m.observe("editor", 1, now), None);
    assert_eq!(m.observe("writer", 1, now), Some(2));
    assert_eq!(m.observe("writer", 1, now), None);
    assert_eq!(m.observe("writer", 2, now), None);
    assert_eq!(m.observe("editor", 2, now), Some(1));
    // Refusal must not start a fight over the foreground language.
    assert_eq!(m.observe("editor", 2, now + Duration::from_secs(1)), None);
    for i in 0..100 {
        m.observe(&i.to_string(), 1, now);
    }
    assert_eq!(m.recent.len(), 64);
    assert_eq!(m.observe("editor", 1, now), None);
}
