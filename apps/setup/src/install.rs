//! Installing SoundCraft for the current Windows account: close a copy in the target folder,
//! unpack the embedded build, add shortcuts, register the app and leave an uninstaller behind.
//! Every step uses PowerShell and the file system, so the installer needs no administrator rights.

use std::path::{Path, PathBuf};

/// Where the installer puts SoundCraft: the same per-account folder the MSI uses by default.
pub fn install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let base = match std::env::var_os("LOCALAPPDATA") {
            Some(local) => local.to_string_lossy().into_owned(),
            None => match std::env::var_os("USERPROFILE") {
                Some(home) => format!("{}\\AppData\\Local", home.to_string_lossy()),
                None => r"C:\Users\Public".to_string(),
            },
        };
        PathBuf::from(format!("{base}\\Programs\\ArtCraft\\SoundCraft"))
    }
    #[cfg(not(windows))]
    {
        // Shown only when the installer window is built on another system for checks.
        PathBuf::from(r"C:\Users\you\AppData\Local\Programs\ArtCraft\SoundCraft")
    }
}

/// Start the installed app on its own, without the installer as its parent window.
pub fn open(exe: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        let mut command = std::process::Command::new(exe);
        if let Some(dir) = exe.parent() {
            command.current_dir(dir);
        }
        command.creation_flags(DETACHED_PROCESS).spawn().map_err(|e| format!("Could not start SoundCraft: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err("SoundCraft runs on Windows. Run this installer on Windows.".into())
    }
}

/// Install the packaged build and report progress (step text, fraction done) as it goes.
pub fn install(payload: &[u8], report: &mut dyn FnMut(&'static str, f32)) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        windows::install(payload, report)
    }
    #[cfg(not(windows))]
    {
        let _ = (payload, report);
        Err("This installer installs SoundCraft on Windows. On this system, use the package for your system.".into())
    }
}

#[cfg(windows)]
mod windows {
    use super::{PathBuf, install_dir};
    use std::process::Command;

    const CLOSE_PS: &str = include_str!("ps/close.ps1");
    const UNPACK_PS: &str = include_str!("ps/unpack.ps1");
    const SHORTCUTS_PS: &str = include_str!("ps/shortcuts.ps1");
    const REGISTER_PS: &str = include_str!("ps/register.ps1");
    const UNINSTALL_PS: &str = include_str!("ps/uninstall.ps1");

    pub fn install(payload: &[u8], report: &mut dyn FnMut(&'static str, f32)) -> Result<PathBuf, String> {
        if payload.is_empty() {
            return Err("This copy of the installer has no files in it. Build it with packaging/windows/setup.sh.".into());
        }
        let dest = install_dir();
        let dest_text = dest.to_string_lossy().into_owned();
        let exe = dest.join("soundcraft.exe");
        let exe_text = exe.to_string_lossy().into_owned();

        report("Closing SoundCraft if it is open", 0.08);
        run_ps(CLOSE_PS, &[("SC_DEST", &dest_text)])?;

        report("Copying the files", 0.2);
        std::fs::create_dir_all(&dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
        let zip = std::env::temp_dir().join(format!("soundcraft-setup-{}.zip", std::process::id()));
        std::fs::write(&zip, payload).map_err(|e| format!("Could not write the temporary package: {e}"))?;
        let zip_text = zip.to_string_lossy().into_owned();
        let unpacked = run_ps(UNPACK_PS, &[("SC_DEST", &dest_text), ("SC_ZIP", &zip_text)]);
        let _ = std::fs::remove_file(&zip);
        unpacked?;

        report("Adding shortcuts", 0.55);
        run_ps(SHORTCUTS_PS, &[("SC_DEST", &dest_text), ("SC_EXE", &exe_text)])?;

        report("Registering SoundCraft", 0.75);
        std::fs::write(dest.join("uninstall.ps1"), UNINSTALL_PS).map_err(|e| format!("Could not write the uninstaller: {e}"))?;
        run_ps(
            REGISTER_PS,
            &[("SC_DEST", &dest_text), ("SC_EXE", &exe_text), ("SC_VERSION", super::super::VERSION), ("SC_PUBLISHER", super::super::PUBLISHER)],
        )?;

        report("Finishing", 0.95);
        if !exe.is_file() {
            return Err("The files were copied, but soundcraft.exe is missing from the install folder.".into());
        }
        Ok(exe)
    }

    /// Run a PowerShell script embedded in the installer. Values reach it through environment
    /// variables, so paths with spaces or quotes need no escaping.
    fn run_ps(script: &str, envs: &[(&str, &str)]) -> Result<(), String> {
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
        command.stdin(std::process::Stdio::null());
        for (name, value) in envs {
            command.env(name, value);
        }
        let out = command.output().map_err(|e| format!("Could not start PowerShell: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let message = stderr.trim();
        Err(if message.is_empty() { format!("Windows PowerShell failed ({})", out.status) } else { message.to_string() })
    }
}
