//! Start with Windows via HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
//!
//! Windows 11 also keeps a per-entry on/off flag in
//! HKCU\...\Explorer\StartupApproved\Run (the switch in Task Manager → Startup apps).
//! Recent builds skip Run entries that have no flag there, so we write "enabled" ourselves.
//! The flag is 12 bytes: first byte even (02/06) = enabled, odd (03/07) = disabled.

use std::path::Path;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::{RegKey, RegValue};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "BatteryTray";

fn approval() -> Option<Vec<u8>> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(APPROVED, KEY_READ)
        .and_then(|k| k.get_raw_value(VALUE))
        .ok()
        .map(|v| v.bytes)
}

fn set_approved(enabled: bool) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(APPROVED)?;
    let mut bytes = vec![0u8; 12];
    bytes[0] = if enabled { 0x02 } else { 0x03 };
    k.set_raw_value(VALUE, &RegValue { bytes, vtype: winreg::enums::REG_BINARY })
}

fn write_run(exe: &Path) -> std::io::Result<()> {
    let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    run.set_value(VALUE, &format!("\"{}\"", exe.display()))
}

/// On = Run entry exists and Task Manager has not disabled it.
pub fn is_enabled() -> bool {
    let has_run = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(VALUE))
        .is_ok();
    let disabled = approval().is_some_and(|b| b.first().is_some_and(|f| f & 1 == 1));
    has_run && !disabled
}

/// Turn autostart on or off for the running exe.
pub fn set(enabled: bool) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    set_for(&exe, enabled)
}

/// Autostart pointing at a specific exe (used by the installer and the menu).
pub fn set_for(exe: &Path, enabled: bool) -> std::io::Result<()> {
    if enabled {
        write_run(exe)?;
        set_approved(true)
    } else {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((run, _)) = hkcu.create_subkey(RUN) {
            match run.delete_value(VALUE) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        if let Ok((k, _)) = hkcu.create_subkey(APPROVED) {
            let _ = k.delete_value(VALUE);
        }
        Ok(())
    }
}

/// Called at startup of the installed copy: keep the Run path current and add the
/// "enabled" flag if it is missing (older versions did not write it). A "disabled" flag set
/// by the user in Task Manager is left alone.
pub fn refresh_path() {
    if !crate::install::running_installed() {
        return;
    }
    let has_run = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(VALUE))
        .is_ok();
    if !has_run {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = write_run(&exe);
    }
    if approval().is_none() {
        let _ = set_approved(true);
    }
}
