//! Desktop notifications.

/// macOS: Notification Center through AppleScript. The newer notification API only works for
/// signed .app bundles, and the old one that notify-rust uses shows nothing for a bare binary.
/// The texts go in as arguments, never into the script source, so device names cannot inject code.
#[cfg(target_os = "macos")]
pub fn show(title: &str, body: &str) {
    let result = std::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 2 of argv) with title (item 1 of argv)",
        ])
        .args(["-e", "end run", title, body])
        .status();
    if let Err(e) = result {
        eprintln!("battery-tray: notification failed: {e}");
    }
}

/// Linux: `org.freedesktop.Notifications` over D-Bus (KDE, GNOME, XFCE, dunst, mako...).
#[cfg(target_os = "linux")]
pub fn show(title: &str, body: &str) {
    let result = notify_rust::Notification::new()
        .appname("Battery Tray")
        .summary(title)
        .body(body)
        .icon("battery-caution")
        .show();
    if let Err(e) = result {
        eprintln!("battery-tray: notification failed: {e}");
    }
}
