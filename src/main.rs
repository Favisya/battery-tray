#![windows_subsystem = "windows"]
//! Battery Tray: battery level of wireless headsets, mice and controllers in the Windows tray,
//! the macOS menu bar or a Linux panel (KDE, GNOME, XFCE...).

mod i18n;
mod icon;
mod model;
mod platform;
mod sources;
mod theme;
mod tray;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if !run_tool(&args) {
        platform::run(&args);
    }
}

/// Command-line tools that work the same on every platform. Returns true if one ran.
fn run_tool(args: &[String]) -> bool {
    let value = |flag: &str| -> Option<Vec<&str>> {
        let pos = args.iter().position(|a| a == flag)?;
        Some(args[pos + 1..].iter().map(String::as_str).collect())
    };

    // `--dump [file]`: poll once, print or write the results (for diagnostics and bug reports).
    if let Some(rest) = value("--dump") {
        let nl = if cfg!(windows) { "\r\n" } else { "\n" };
        let readings = sources::Sources::new().poll();
        let text: String = readings.iter().map(|r| format!("{} [{}]{nl}", r.label(), r.source)).collect();
        let text = if text.is_empty() { format!("no devices{nl}") } else { text };
        match rest.first() {
            Some(file) => {
                let _ = std::fs::write(file, text);
            }
            None => print!("{text}"),
        }
        return true;
    }
    // Dev: `--render out.png|out.bmp <size> <level|none> [charging|app]`: one icon as a file
    // (PNG on macOS and Linux only); `app` = the application icon style.
    if let Some(rest) = value("--render") {
        let get = |i: usize| rest.get(i).copied().unwrap_or("");
        let size: i32 = get(1).parse().unwrap_or(64);
        icon::render_file(get(0), size, get(2).parse::<u8>().ok(), get(3) == "charging", get(3) == "app");
        return true;
    }
    // Dev: icons for several levels and sizes in one BMP.
    if let Some(rest) = value("--preview") {
        icon::preview(rest.first().copied().unwrap_or("preview.bmp"));
        return true;
    }
    // Dev: the multi-size app icon for assets/icon.ico.
    if let Some(rest) = value("--write-ico") {
        icon::write_ico(rest.first().copied().unwrap_or("icon.ico"));
        return true;
    }
    false
}
