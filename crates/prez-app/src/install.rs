// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Setup. A double-click on `PREZ-Setup-*.exe` (this app with `prez.exe`
//! built in) or on `prez-app.exe` unpacked from a release zip asks first and
//! reports the result in a message box; `prez-app --install` does the same
//! without asking. Either way it:
//! - copies the app and the `prez` CLI to `<prez home>/bin`,
//! - writes the icon and adds "PREZ" shortcuts to the Desktop and Start menu,
//! - registers PREZ to start in the background at sign-in (it then opens its
//!   window whenever Claude starts),
//! - installs the hooks of Claude Code and the other agents found (`prez init`),
//! - removes what the old "sqz" name left behind (shortcuts, autostart),
//! - registers PREZ in Settings → Apps, whose Uninstall runs `--uninstall`.
//!
//! The result goes to `<prez home>/install.log` (a windowed app has no console).

use crate::{feed, icon};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PREZ";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `prez.exe`, built into the one-file installer (`PREZ_EMBED_CLI` at build
/// time); empty in a plain build.
static EMBEDDED_CLI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/prez-cli.bin"));

/// This copy runs from the installed folder.
fn in_bin() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(dir) = exe.parent() else { return false };
    matches!((fs::canonicalize(dir), fs::canonicalize(feed::prez_home().join("bin"))), (Ok(a), Ok(b)) if a == b)
}

/// A setup file or an unpacked release (it carries `prez.exe` or has it
/// beside it), not the installed copy.
pub fn is_installer() -> bool {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("prez.exe").exists())).unwrap_or(false);
    (beside || !EMBEDDED_CLI.is_empty()) && !in_bin()
}

pub fn run(interactive: bool) {
    let home = feed::prez_home();
    if interactive
        && !ask(&format!(
            "Install PREZ {VERSION}?\n\n\
             PREZ saves tokens for AI coding agents: it shortens long command output before the model reads it.\n\n\
             It installs for your Windows user only (no administrator rights) to\n{}\n\
             adds PREZ to the Start menu and the desktop, and starts with Windows.\n\n\
             It adds its hooks to the settings of Claude Code and, if they are on this PC, of OpenAI Codex, \
             GitHub Copilot CLI and Google Antigravity.",
            home.join("bin").display()
        ))
    {
        return;
    }
    let result = install();
    let report = match &result {
        Ok(lines) => lines.join("\n"),
        Err(e) => format!("FAILED: {e}"),
    };
    let _ = fs::create_dir_all(&home);
    let _ = fs::write(home.join("install.log"), report + "\n");
    if interactive {
        match result {
            Ok(_) => info(&format!(
                "PREZ {VERSION} is installed.\n\n\
                 The dashboard is starting now (PREZ icon in the notification area).\n\
                 Restart Claude Code, Codex, Copilot CLI or Antigravity so they use PREZ.\n\
                 Codex asks you once to trust the new hook: type /hooks in it.\n\n\
                 Uninstall: Settings → Apps → PREZ.\n\nhttps://github.com/Hadifard/prez-ai"
            )),
            Err(e) => error(&format!("PREZ could not be installed:\n\n{e}\n\nDetails: {}", home.join("install.log").display())),
        }
    }
}

/// `prez-app --uninstall`: everything setup added, except the savings history.
pub fn uninstall(interactive: bool) {
    let home = feed::prez_home();
    let bin = home.join("bin");
    if interactive
        && !ask_no_default(&format!(
            "Remove PREZ?\n\nThis removes the program, its shortcuts and autostart, and its hooks in Claude Code and other agents.\n\
             Your savings history in {} is kept.",
            home.display()
        ))
    {
        return;
    }
    let cli = bin.join("prez.exe");
    if cli.exists() {
        for args in [&["init", "--uninstall"][..], &["init", "--agent", "codex", "--uninstall"], &["init", "--agent", "copilot", "--uninstall"], &["init", "--agent", "antigravity", "--uninstall"]] {
            let _ = hidden(Command::new(&cli).args(args)).status();
        }
    }
    close_running();
    let dir = bin.display().to_string().replace('\'', "''");
    let script = format!(
        "foreach ($d in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ \
           Remove-Item -LiteralPath (Join-Path $d 'PREZ.lnk') -ErrorAction SilentlyContinue }}; \
         Unregister-ScheduledTask -TaskName 'PREZ' -Confirm:$false -ErrorAction SilentlyContinue; \
         $up = [Environment]::GetEnvironmentVariable('Path', 'User'); \
         if ($up) {{ [Environment]::SetEnvironmentVariable('Path', (($up -split ';') | Where-Object {{ $_ -and $_ -ne '{dir}' }}) -join ';', 'User') }}"
    );
    let _ = hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script])).status();
    let _ = hidden(Command::new("reg").args(["delete", RUN_KEY, "/v", "PREZ", "/f"])).status();
    let _ = hidden(Command::new("reg").args(["delete", UNINSTALL_KEY, "/f"])).status();
    // The program folder goes once this process has exited.
    let mut rm = Command::new("cmd");
    #[cfg(windows)]
    {
        // cmd does not understand Rust's quoting of arguments: pass the line as is.
        use std::os::windows::process::CommandExt;
        rm.raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", bin.display()));
    }
    let _ = hidden(&mut rm).spawn();
    if interactive {
        info(&format!("PREZ has been removed.\n\nYour savings history is still in {}; delete that folder to remove it too.", home.display()));
    }
}

/// The Settings → Apps entry.
fn register_uninstall(exe: &Path, bin: &Path) -> bool {
    let size_kb = fs::read_dir(bin).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum::<u64>() / 1024).unwrap_or(0);
    let values: Vec<(&str, &str, String)> = vec![
        ("DisplayName", "REG_SZ", "PREZ".into()),
        ("DisplayVersion", "REG_SZ", VERSION.into()),
        ("Publisher", "REG_SZ", "Hadi Sarhangi Fard".into()),
        ("DisplayIcon", "REG_SZ", bin.join("prez.ico").display().to_string()),
        ("InstallLocation", "REG_SZ", bin.display().to_string()),
        ("UninstallString", "REG_SZ", format!("\"{}\" --uninstall", exe.display())),
        ("QuietUninstallString", "REG_SZ", format!("\"{}\" --uninstall --quiet", exe.display())),
        ("URLInfoAbout", "REG_SZ", "https://github.com/Hadifard/prez-ai".into()),
        ("HelpLink", "REG_SZ", "https://github.com/Hadifard/prez-ai/issues".into()),
        ("EstimatedSize", "REG_DWORD", size_kb.to_string()),
        ("NoModify", "REG_DWORD", "1".into()),
        ("NoRepair", "REG_DWORD", "1".into()),
    ];
    let mut ok = true;
    for (name, kind, data) in &values {
        ok &= hidden(Command::new("reg").args(["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", data, "/f"]))
            .stdout(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    }
    ok
}

#[cfg(windows)]
fn message(text: &str, style: u32) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (t, c) = (wide(text), wide("PREZ Setup"));
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), style | 0x0001_0000 /* MB_SETFOREGROUND */) }
}
#[cfg(not(windows))]
fn message(_: &str, _: u32) -> i32 {
    6
}
fn ask(text: &str) -> bool {
    message(text, 0x04 | 0x20) == 6 // MB_YESNO | MB_ICONQUESTION → IDYES
}
/// Like `ask`, but No is the default button: Enter does not confirm.
fn ask_no_default(text: &str) -> bool {
    message(text, 0x04 | 0x30 | 0x100) == 6 // MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2
}
fn info(text: &str) {
    message(text, 0x40);
}
fn error(text: &str) {
    message(text, 0x10);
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
    close_running();
    std::thread::sleep(std::time::Duration::from_millis(500));
    copy_replacing(&src, &exe)?;
    log.push(format!("app: {}", exe.display()));

    let dst = bin.join("prez.exe");
    let beside = src.parent().map(|d| d.join("prez.exe")).filter(|p| p.exists());
    let have_cli = match beside {
        Some(cli) => copy_replacing(&cli, &dst).map(|_| true)?,
        None if !EMBEDDED_CLI.is_empty() => write_replacing(&dst, EMBEDDED_CLI).map(|_| true)?,
        None => false,
    };
    if have_cli {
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
    log.push(format!("Settings → Apps entry: {}", if register_uninstall(&exe, &bin) { "ok" } else { "FAILED" }));
    // Start the installed copy through the Task Scheduler, outside any job
    // object of the process that ran the installer.
    let started = hidden(Command::new("schtasks").args(["/run", "/tn", "PREZ"])).status().map(|s| s.success()).unwrap_or(false);
    log.push(format!("started: {}", if started { "yes" } else { "no" }));
    Ok(log)
}

/// Close the running dashboard, but not this installer.
fn close_running() {
    let me = format!("PID ne {}", std::process::id());
    let close = || {
        let _ = hidden(Command::new("taskkill").args(["/F", "/IM", "prez-app.exe", "/FI", &me])).status();
    };
    #[cfg(windows)]
    crate::tray::close_running(close);
    #[cfg(not(windows))]
    close();
}

fn write_replacing(dst: &Path, bytes: &[u8]) -> Result<(), String> {
    if dst.exists() {
        let old = dst.with_extension("old");
        let _ = fs::remove_file(&old);
        fs::rename(dst, &old).map_err(|e| format!("replace {}: {e}", dst.display()))?;
    }
    fs::write(dst, bytes).map_err(|e| format!("write {}: {e}", dst.display()))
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
