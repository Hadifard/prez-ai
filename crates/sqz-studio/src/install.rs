//! `sqz-studio --install`: copy the app next to sqz, write its icon, and
//! add "sqz Studio" shortcuts to the Desktop and the Start menu.
//! The result is written to `<sqz home>/studio-install.log`, because a
//! windowed app has no console to print to.

use crate::{feed, icon};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

pub fn run() {
    let report = match install() {
        Ok(lines) => lines.join("\n"),
        Err(e) => format!("FAILED: {e}"),
    };
    let home = feed::sqz_home();
    let _ = fs::create_dir_all(&home);
    let _ = fs::write(home.join("studio-install.log"), report + "\n");
}

fn install() -> Result<Vec<String>, String> {
    let mut log = Vec::new();
    let bin = feed::sqz_home().join("bin");
    fs::create_dir_all(&bin).map_err(|e| e.to_string())?;

    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = bin.join("sqz-studio.exe");
    let same = matches!((fs::canonicalize(&src), fs::canonicalize(&exe)), (Ok(a), Ok(b)) if a == b);
    if !same {
        if exe.exists() {
            let old = exe.with_extension("old");
            let _ = fs::remove_file(&old);
            fs::rename(&exe, &old).map_err(|e| format!("sqz Studio is running; close it first ({e})"))?;
        }
        fs::copy(&src, &exe).map_err(|e| format!("copy: {e}"))?;
    }
    log.push(format!("app: {}", exe.display()));

    // sqz.exe next to the studio, so the "enable" button works.
    if let Some(dir) = src.parent() {
        let cli = dir.join("sqz.exe");
        let dst = bin.join("sqz.exe");
        if cli.exists() && !dst.exists() {
            let _ = fs::copy(&cli, &dst);
        }
    }

    let ico = bin.join("sqz-studio.ico");
    fs::write(&ico, icon::ico()).map_err(|e| format!("icon: {e}"))?;
    log.push(format!("icon: {}", ico.display()));

    let ps = |s: &PathBuf| s.display().to_string().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; $w = New-Object -ComObject WScript.Shell; \
         foreach ($d in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ \
           $p = Join-Path $d 'sqz Studio.lnk'; $s = $w.CreateShortcut($p); \
           $s.TargetPath = '{exe}'; $s.WorkingDirectory = '{dir}'; $s.IconLocation = '{ico},0'; \
           $s.Description = 'sqz Studio: live token savings'; $s.Save(); Write-Output $p }}",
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
        log.push(format!("shortcut: {line}"));
    }
    Ok(log)
}

/// Add the Start menu shortcut if it is missing. Called at every normal start:
/// when the installer runs inside a packaged app (such as the Claude desktop
/// app), its Start menu shortcut is redirected to that app's private folder,
/// so the first launch from the Desktop puts a real one in place.
pub fn ensure_start_menu() {
    let Some(appdata) = std::env::var_os("APPDATA") else { return };
    let lnk = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\sqz Studio.lnk");
    if lnk.exists() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let bin = feed::sqz_home().join("bin");
    if exe.parent() != Some(bin.as_path()) {
        return; // only for the installed copy
    }
    let ps = |s: &std::path::Path| s.display().to_string().replace('\'', "''");
    let script = format!(
        "$w = New-Object -ComObject WScript.Shell; $s = $w.CreateShortcut('{lnk}'); $s.TargetPath = '{exe}'; \
         $s.WorkingDirectory = '{dir}'; $s.IconLocation = '{ico},0'; $s.Description = 'sqz Studio: live token savings'; $s.Save()",
        lnk = ps(&lnk),
        exe = ps(&exe),
        dir = ps(&bin),
        ico = ps(&bin.join("sqz-studio.ico")),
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
