// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Notice when Claude starts (the desktop app or Claude Code), so PREZ can
//! open its window at the same moment.

use std::thread;
use std::time::Duration;

/// Calls `f` each time Claude goes from not running to running.
/// With `already_shown`, a Claude that is running at start does not count.
pub fn on_claude_start(already_shown: bool, f: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        let mut was = if already_shown { claude_running() } else { false };
        loop {
            let now = claude_running();
            if now && !was {
                f();
            }
            was = now;
            thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(windows)]
fn claude_running() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut entry) != 0;
        while ok {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if name.eq_ignore_ascii_case("claude.exe") {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
fn claude_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "-i", "claude"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
