//! Is the taskbar / menu bar / panel light? Then the icon is drawn black instead of white.

/// Windows: the taskbar follows the "system" (not "apps") light/dark mode.
#[cfg(windows)]
pub fn light_panel() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map(|v| v == 1)
        .unwrap_or(false)
}

/// macOS: the menu bar is dark only in Dark mode; `AppleInterfaceStyle` is absent in Light mode.
#[cfg(target_os = "macos")]
pub fn light_panel() -> bool {
    std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .map(|o| {
            !String::from_utf8_lossy(&o.stdout)
                .trim()
                .eq_ignore_ascii_case("dark")
        })
        .unwrap_or(false)
}

/// Linux: KDE Plasma panels follow the color scheme. GNOME (and Ubuntu) keep the top bar dark,
/// and so do most other desktops by default.
#[cfg(target_os = "linux")]
pub fn light_panel() -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_uppercase();
    desktop.contains("KDE") && kde_light()
}

#[cfg(target_os = "linux")]
fn kde_light() -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    let Some(text) = config.and_then(|c| std::fs::read_to_string(c.join("kdeglobals")).ok()) else {
        return true; // nothing customized: default Breeze is light
    };
    if let Some(rgb) = ini_value(&text, "Colors:Window", "BackgroundNormal") {
        let c: Vec<f32> = rgb
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        if let [r, g, b] = c[..] {
            return 0.299 * r + 0.587 * g + 0.114 * b > 128.0;
        }
    }
    !ini_value(&text, "General", "ColorScheme").is_some_and(|s| s.to_lowercase().contains("dark"))
}

/// Value of `key` in `[section]` of a KDE-style ini file.
#[cfg(target_os = "linux")]
fn ini_value<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let header = format!("[{section}]");
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == header;
        } else if inside {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim());
                }
            }
        }
    }
    None
}
