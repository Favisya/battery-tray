//! Start with Windows via HKCU\Software\Microsoft\Windows\CurrentVersion\Run.

use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager stores "disabled" for startup entries.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "BatteryTray";

fn command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

/// Autostart pointing at a specific exe (used by the installer).
pub fn set_for(exe: &std::path::Path, enabled: bool) -> std::io::Result<()> {
    if !enabled {
        return set(false);
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu.create_subkey(RUN)?;
    run.set_value(VALUE, &format!("\"{}\"", exe.display()))?;
    if let Ok(k) = hkcu.open_subkey_with_flags(APPROVED, KEY_WRITE) {
        let _ = k.delete_value(VALUE);
    }
    Ok(())
}

pub fn is_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(VALUE))
        .is_ok()
}

pub fn set(enabled: bool) -> std::io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu.create_subkey(RUN)?;
    if enabled {
        let cmd = command().ok_or_else(|| std::io::Error::other("exe path unknown"))?;
        run.set_value(VALUE, &cmd)?;
        // Clear a "disabled in Task Manager" mark so the entry really runs.
        if let Ok(k) = hkcu.open_subkey_with_flags(APPROVED, KEY_WRITE) {
            let _ = k.delete_value(VALUE);
        }
    } else {
        match run.delete_value(VALUE) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// If autostart is on but points at an old exe location, update it (only for the installed copy,
/// so a portable copy started once does not steal autostart).
pub fn refresh_path() {
    if is_enabled() && crate::install::running_installed() {
        let _ = set(true);
    }
}
