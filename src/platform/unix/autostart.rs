//! Start at login: a LaunchAgent in `~/Library/LaunchAgents` on macOS,
//! a `.desktop` file in `~/.config/autostart` on Linux (XDG autostart: KDE, GNOME, XFCE...).

use std::path::PathBuf;

use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};

/// LaunchAgent label / `.desktop` file name.
#[cfg(target_os = "macos")]
const NAME: &str = "io.github.favisya.battery-tray";
#[cfg(not(target_os = "macos"))]
const NAME: &str = "battery-tray";

/// The file to start at login. Inside an AppImage `current_exe` is a temporary mount
/// (`/tmp/.mount_*`) that is gone after logout: the AppImage runtime puts the real file in `$APPIMAGE`.
fn program() -> Result<PathBuf, String> {
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    match appimage {
        Some(path) if cfg!(target_os = "linux") && path.is_absolute() && path.is_file() => Ok(path),
        _ => std::env::current_exe().map_err(|e| e.to_string()),
    }
}

fn launcher() -> Result<AutoLaunch, String> {
    let exe = program()?;
    let path = exe.to_str().ok_or("the program path is not valid UTF-8")?;
    AutoLaunchBuilder::new()
        .set_app_name(NAME)
        .set_app_path(path)
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
        .build()
        .map_err(|e| e.to_string())
}

pub fn is_enabled() -> bool {
    launcher().is_ok_and(|l| l.is_enabled().unwrap_or(false))
}

/// Turn autostart on or off for the running executable.
pub fn set(enabled: bool) -> Result<(), String> {
    let launcher = launcher()?;
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| e.to_string())
}
