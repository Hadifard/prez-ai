// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Keeps one PREZ icon beside the clock.
//!
//! Windows leaves a program's icon behind when the program is closed by force
//! (an update, Task Manager, a crash) and only clears it when the pointer
//! passes over it, so dead icons pile up. PREZ removes its own instead:
//! - setup and uninstall remove the icon of the copy they close ([`close_running`]);
//! - at start, PREZ removes the icon its last run left, if that run was cut
//!   short ([`clean_last`]); the icon's window is kept in `<prez home>/tray.json`.

use crate::feed;
use serde_json::{json, Value};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIM_DELETE, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsWindow};

/// The program whose icons these are.
const APP: &str = "prez-app.exe";
/// Window class of an icon made by the `tray-icon` crate; other programs use it too.
const ICON_CLASS: &str = "tray_icon_app";

/// Close every other running copy of the dashboard, icon included.
pub fn close_running(close: impl FnOnce()) {
    let icons = icon_windows();
    close();
    for w in icons {
        // A closed program's windows can outlive it for a moment.
        for _ in 0..40 {
            if unsafe { IsWindow(w) } == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        remove_dead(w);
    }
}

/// Remove the icon of the last run, if that run could not do it itself.
pub fn clean_last() {
    let last = std::fs::read_to_string(file()).ok().and_then(|t| parse(&t));
    if let Some(w) = last {
        remove_dead(w as HWND);
    }
}

/// Keep the icon's window for [`clean_last`].
pub fn remember(icon: HWND) {
    let _ = std::fs::write(file(), json!({ "window": icon as i64 }).to_string());
}

fn file() -> std::path::PathBuf {
    feed::prez_home().join("tray.json")
}

fn parse(text: &str) -> Option<i64> {
    serde_json::from_str::<Value>(text).ok()?["window"].as_i64().filter(|&w| w != 0)
}

/// Remove the icons of a window that is gone. A window that exists is left
/// alone: it is a running program's, or its number has been given to another.
fn remove_dead(window: HWND) {
    unsafe {
        if IsWindow(window) != 0 {
            return;
        }
        // tray-icon numbers icons and their ids from one counter, starting at 1.
        for id in 1..=4 {
            let mut icon: NOTIFYICONDATAW = std::mem::zeroed();
            icon.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            icon.hWnd = window;
            icon.uID = id;
            Shell_NotifyIconW(NIM_DELETE, &icon);
        }
    }
}

/// The icon windows of the other running copies of the dashboard.
fn icon_windows() -> Vec<HWND> {
    let class: Vec<u16> = ICON_CLASS.encode_utf16().chain([0]).collect();
    let mut found = Vec::new();
    let mut w: HWND = null_mut();
    loop {
        w = unsafe { FindWindowExW(null_mut(), w, class.as_ptr(), std::ptr::null()) };
        if w.is_null() {
            return found;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(w, &mut pid) };
        if pid != std::process::id() && program(pid).is_some_and(|p| is_app(&p)) {
            found.push(w);
        }
    }
}

fn is_app(path: &str) -> bool {
    path.rsplit(['\\', '/']).next().is_some_and(|name| name.eq_ignore_ascii_case(APP))
}

/// Full path of a process's program.
fn program(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(p);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_own_program() {
        assert!(is_app(r"C:\Users\a\.prez\bin\prez-app.exe"));
        assert!(is_app("PREZ-APP.EXE"));
        assert!(!is_app(r"C:\prez-app.exe\other.exe"));
        assert!(!is_app(r"C:\x\not-prez-app.exe"));
    }

    #[test]
    fn reads_the_kept_window() {
        assert_eq!(parse(r#"{"window":329812}"#), Some(329812));
        assert_eq!(parse(r#"{"window":0}"#), None);
        assert_eq!(parse("{"), None);
        assert_eq!(parse(""), None);
    }
}
