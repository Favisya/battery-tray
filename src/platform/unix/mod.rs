//! macOS and Linux: a tray icon through tray-icon (NSStatusItem in the macOS menu bar,
//! StatusNotifierItem on Linux panels), desktop notifications, autostart at login.
//!
//! The tray state and its reactions live in [`app`]; only the event loop differs:
//! macOS needs the AppKit loop on the main thread (tao), Linux needs none, because the
//! StatusNotifierItem runs on its own D-Bus thread.

mod app;
mod autostart;
mod instance;
mod notify;

#[cfg(target_os = "linux")]
#[path = "loop_linux.rs"]
mod event_loop;
#[cfg(target_os = "macos")]
#[path = "loop_macos.rs"]
mod event_loop;

/// macOS/Linux command-line switches, then the tray.
pub fn run(args: &[String]) {
    // `battery-tray --autostart on|off`: same switch as in the menu, for scripts.
    if let Some(pos) = args.iter().position(|a| a == "--autostart") {
        let on = args.get(pos + 1).is_none_or(|s| s == "on");
        if let Err(e) = autostart::set(on) {
            eprintln!("battery-tray: {e}");
            std::process::exit(1);
        }
        return;
    }
    // Diagnostics: shows a sample low-battery notification and exits.
    if args.iter().any(|a| a == "--notify-test") {
        notify::show(crate::tray::low_battery_title(), "Battery Tray: 15%");
        return;
    }
    let Some(_lock) = instance::acquire() else {
        eprintln!("battery-tray: already running");
        return;
    };
    event_loop::run();
}
