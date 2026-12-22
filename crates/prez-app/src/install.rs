// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! `prez-app --install`:
//! - copies the app and the `prez` CLI to `<prez home>/bin`,
//! - writes the icon and adds "PREZ" shortcuts to the Desktop and Start menu,
//! - registers PREZ to start in the background at sign-in (it then opens its
//!   window whenever Claude starts),
//! - installs the Claude Code hook (`prez init`),
//! - removes what the old "sqz" name left behind (shortcuts, autostart).
//!
//! The result goes to `<prez home>/install.log` (a windowed app has no console).

use crate::{feed, icon};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Running from an unpacked release (prez.exe beside us) rather than from the installed folder.
pub fn is_unpacked_release() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(dir) = exe.parent() else { return false };
    let installed = feed::prez_home().join("bin");
    let same = match (fs::canonicalize(dir), fs::canonicalize(&installed)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    dir.join("prez.exe").exists() && !same
}

pub fn run() {
    let report = match install() {
        Ok(lines) => lines.join("\n"),
        Err(e) => format!("FAILED: {e}"),
    };
    let home = feed::prez_home();
    let _ = fs::create_dir_all(&home);
    let _ = fs::write(home.join("install.log"), report + "\n");
}

fn install() -> Result<Vec<String>, String> {
    prez_core::settings::migrate_legacy();
    let mut log = Vec::new();
    let bin = feed::prez_home().join("bin");
    fs::create_dir_all(&bin).map_err(|e| e.to_string())?;

    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = bin.join("prez-app.exe");
    // An update: close the running dashboard (not this installer), so its
    // files can be replaced and the new version starts below.
    let me = format!("PID ne {}", std::process::id());
    let _ = hidden(Command::new("taskkill").args(["/F", "/IM", "prez-app.exe", "/FI", &me])).status();
    std::thread::sleep(std::time::Duration::from_millis(500));
    copy_replacing(&src, &exe)?;
    log.push(format!("app: {}", exe.display()));

    if let Some(cli) = src.parent().map(|d| d.join("prez.exe")).filter(|p| p.exists()) {
        let dst = bin.join("prez.exe");
        copy_replacing(&cli, &dst)?;
        log.push(format!("cli: {}", dst.display()));
        let st = hidden(&mut Command::new(&dst)).arg("init").status().map_err(|e| format!("prez init: {e}"))?;
        log.push(format!("hook: prez init {}", if st.success() { "ok" } else { "FAILED" }));
    }

    let ico = bin.join("prez.ico");
    fs::write(&ico, icon::ico()).map_err(|e| format!("icon: {e}"))?;

    let ps = |s: &Path| s.display().to_string().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; $w = New-Object -ComObject WScript.Shell; \
         foreach ($d in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ \
           Remove-Item -LiteralPath (Join-Path $d 'sqz Studio.lnk') -ErrorAction SilentlyContinue; \
           $p = Join-Path $d 'PREZ.lnk'; $s = $w.CreateShortcut($p); \
           $s.TargetPath = '{exe}'; $s.WorkingDirectory = '{dir}'; $s.IconLocation = '{ico},0'; \
           $s.Description = 'PREZ - token-saving output compression for AI coding agents'; $s.Save(); Write-Output ('shortcut: ' + $p) }}; \
         $a = New-ScheduledTaskAction -Execute '{exe}' -WorkingDirectory '{dir}'; \
         $t = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0 -MultipleInstances IgnoreNew; \
         Register-ScheduledTask -TaskName 'PREZ' -Action $a -Settings $t -Description 'Starts PREZ outside Claude' -Force | Out-Null; \
         Write-Output 'scheduled task: PREZ'; \
         $up = [Environment]::GetEnvironmentVariable('Path', 'User'); if ($null -eq $up) {{ $up = '' }}; \
         if (($up -split ';') -notcontains '{dir}') {{ [Environment]::SetEnvironmentVariable('Path', ($up.TrimEnd(';') + ';{dir}').TrimStart(';'), 'User'); Write-Output 'PATH: added {dir}' }} \
         else {{ Write-Output 'PATH: ok' }}",
        exe = ps(&exe),
        dir = ps(&bin),
        ico = ps(&ico),
    );
    let out = hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]))
        .output()
        .map_err(|e| format!("powershell: {e}"))?;
    if !out.status.success() {
        return Err(format!("shortcuts: {}", String::from_utf8_lossy(&out.stderr)));
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        log.push(line.to_string());
    }

    let value = format!("\"{}\" --background", exe.display());
    let ok = hidden(Command::new("reg").args(["add", RUN_KEY, "/v", "PREZ", "/t", "REG_SZ", "/d", &value, "/f"]))
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = hidden(Command::new("reg").args(["delete", RUN_KEY, "/v", "sqz", "/f"])).status();
    log.push(format!("autostart at sign-in: {}", if ok { "on" } else { "FAILED" }));
    // Start the installed copy through the Task Scheduler, outside any job
    // object of the process that ran the installer.
    let started = hidden(Command::new("schtasks").args(["/run", "/tn", "PREZ"])).status().map(|s| s.success()).unwrap_or(false);
    log.push(format!("started: {}", if started { "yes" } else { "no" }));
    Ok(log)
}

fn copy_replacing(src: &Path, dst: &Path) -> Result<(), String> {
    if matches!((fs::canonicalize(src), fs::canonicalize(dst)), (Ok(a), Ok(b)) if a == b) {
        return Ok(());
    }
    if dst.exists() {
        // A running copy can be renamed but not overwritten on Windows.
        let old = dst.with_extension("old");
        let _ = fs::remove_file(&old);
        fs::rename(dst, &old).map_err(|e| format!("replace {}: {e}", dst.display()))?;
    }
    fs::copy(src, dst).map_err(|e| format!("copy to {}: {e}", dst.display()))?;
    Ok(())
}

/// Add the Start menu shortcut if it is missing. When the installer runs
/// inside a packaged app (such as the Claude desktop app) its Start menu
/// shortcut lands in that app's private folder; the installed copy fixes
/// that the first time it starts.
pub fn ensure_start_menu() {
    let Some(appdata) = std::env::var_os("APPDATA") else { return };
    let lnk = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\PREZ.lnk");
    if lnk.exists() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let bin = feed::prez_home().join("bin");
    if exe.parent() != Some(bin.as_path()) {
        return;
    }
    let ps = |s: &Path| s.display().to_string().replace('\'', "''");
    let script = format!(
        "$w = New-Object -ComObject WScript.Shell; $s = $w.CreateShortcut('{lnk}'); $s.TargetPath = '{exe}'; \
         $s.WorkingDirectory = '{dir}'; $s.IconLocation = '{ico},0'; $s.Description = 'PREZ - token-saving output compression for AI coding agents'; $s.Save()",
        lnk = ps(&lnk),
        exe = ps(&exe),
        dir = ps(&bin),
        ico = ps(&bin.join("prez.ico")),
    );
    let _ = hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script])).status();
}

/// Run a console program without flashing a console window.
pub fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
