//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
const APP: &str = "Luma Preview";
use smooth_platform::{apps, taskbar, util};
use std::io::Read;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Luma Preview";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Luma Preview")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Luma Preview.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Luma is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("Luma.exe"));
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\""))?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("Luma.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Luma from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("Luma.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    if connected_marker() {
        claude_undo().map_err(wrong)?;
    }
    set_autostart(false)?;
    let _ = std::fs::remove_file(shortcut());
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("LUMA_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    }

    if exe() == to {
        // A running image may be locked until this process exits. No helper,
        // script, delayed command or system-wide reboot registration.
        let old = home().join(format!("Luma-{}.old", std::process::id()));
        std::fs::rename(&to, &old).map_err(wrong)?;
        if std::fs::remove_file(&old).is_err() {
            let message = format!("{}\n\n{}", tr("After closing, delete the remaining file"), old.display());
            ask(&message, MB_OK | MB_ICONINFORMATION);
            return Ok(());
        }
    } else if to.exists() {
        std::fs::remove_file(&to).map_err(wrong)?;
    }
    let _ = std::fs::remove_dir(home());
    ask(tr("Luma has been removed."), MB_OK | MB_ICONINFORMATION);
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("LUMA_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Luma"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--luma-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// The old configuration is restored as data. Luma never executes it.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.dat")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
pub fn connected_marker() -> bool {
    util::data_dir().join("claude.enabled").is_file()
}
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|c| c.contains(FLAG)))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        crate::vault::save(&earlier_line(), &m.get("statusLine")).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    if path.chars().any(|c| c.is_control() || "$`%!\"".contains(c)) {
        return Err(tr("That did not work").into());
    }
    let path = format!("\"{path}\"");
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_atomic(&util::data_dir().join("claude.enabled"), b"1").map_err(|e| e.to_string())?;
    write_settings(m)
}
pub fn claude_undo() -> Result<(), String> {
    let mut m = read_settings()?;
    if line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        let saved: Option<serde_json::Value> = crate::vault::read(&earlier_line()).map_err(|e| e.to_string())?;
        if let Some(line) = saved {
            m.insert("statusLine".into(), line);
        } else {
            m.shift_remove("statusLine");
        }
        write_settings(m)?;
    }
    let _ = std::fs::remove_file(util::data_dir().join("claude.enabled"));
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let _ = std::fs::remove_file(earlier_line());
    Ok(())
}

/// Store just the rate counters. Ignore the rest of the session context.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if let Some(p) = &plan {
        // Never store prompts, session identifiers, directories or model metadata.
        let mut out = serde_json::json!({"rate_limits":{}});
        for w in &p.windows {
            let key = if w.length < 86400 { "five_hour" } else { "seven_day" };
            out["rate_limits"][key] = serde_json::json!({"used_percentage":w.used,"resets_at":w.resets_at});
        }
        let _ = write_atomic(&crate::jobs::claude_file(), out.to_string().as_bytes());
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let cfg = smooth_core::config::Config::load(&crate::app::file("config.toml"));
    smooth_core::i18n::set_language(cfg.general.language);
    let ai = cfg.ai;
    let left = if ai.count == smooth_core::config::Count::Left {
        if smooth_core::i18n::russian() {
            " осталось"
        } else {
            " left"
        }
    } else {
        ""
    };
    let mut out: String = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").chars().filter(|c| !c.is_control()).take(100).collect();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(
            " · {} {:.0}%{left}",
            if smooth_core::i18n::russian() {
                if w.length < 86400 {
                    "5 ч"
                } else {
                    "7 д"
                }
            } else if w.length < 86400 {
                "5h"
            } else {
                "7d"
            },
            ai.shown(w.used / 100.0) * 100.0
        );
    }
    println!("{out}");
}
