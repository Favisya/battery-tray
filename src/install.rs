//! Built-in per-user installer (no admin rights):
//! copies the exe to %LOCALAPPDATA%\Programs\BatteryTray, creates a Start menu shortcut,
//! turns autostart on and registers an entry in Settings → Apps for uninstalling.

use crate::autostart;
use crate::i18n::t;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\BatteryTray";
const TITLE: &str = "Battery Tray";

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join("BatteryTray")
}

pub fn installed_exe() -> PathBuf {
    install_dir().join("battery-tray.exe")
}

fn shortcut_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Battery Tray.lnk"))
}

/// True when this exe is the installed copy.
pub fn running_installed() -> bool {
    let Ok(me) = std::env::current_exe() else { return true };
    same_path(&me, &installed_exe())
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    norm(a) == norm(b)
}

fn ask(text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(TITLE), flags) }
}

fn info(text: &str, error: bool) {
    let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    ask(text, MB_OK | icon);
}

/// Started from somewhere else (Downloads etc.): offer to install. Returns true if the caller should exit.
pub fn offer() -> bool {
    let update = installed_exe().exists();
    let text = if update {
        t(
            "Battery Tray уже установлен. Обновить установленную версию этим файлом?\n\n«Нет» — просто запустить этот файл без установки.",
            "Battery Tray is already installed. Update it with this file?\n\n“No” runs this file without installing.",
        )
    } else {
        t(
            "Установить Battery Tray?\n\n• программа скопируется в вашу папку профиля (права администратора не нужны);\n• появится ярлык в меню «Пуск»;\n• включится автозапуск при входе в Windows;\n• удалить можно в «Параметры → Приложения».\n\n«Нет» — просто запустить без установки.",
            "Install Battery Tray?\n\n• it is copied into your user profile (no admin rights needed);\n• a Start menu shortcut is created;\n• it starts with Windows;\n• uninstall it from Settings → Apps.\n\n“No” runs it without installing.",
        )
    };
    match ask(text, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => {
            match install(true) {
                Ok(()) => {}
                Err(e) => info(&format!("{}: {e}", t("Не удалось установить", "Installation failed")), true),
            }
            true
        }
        IDNO => false,
        _ => true,
    }
}

/// `interactive` = show the "done" message.
pub fn install(interactive: bool) -> std::io::Result<()> {
    let me = std::env::current_exe()?;
    let dir = install_dir();
    let target = installed_exe();
    std::fs::create_dir_all(&dir)?;

    close_running();
    // The old exe may stay locked for a moment after the process exits.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match std::fs::copy(&me, &target) {
            Ok(_) => break,
            Err(e) if Instant::now() < deadline => {
                let _ = e;
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => return Err(e),
        }
    }

    autostart::set_for(&target, true)?;
    let _ = create_shortcut(&target);
    register_uninstall(&target)?;

    std::process::Command::new(&target).spawn()?;
    pin_tray_icon(&target);
    if interactive {
        info(
            t(
                "Battery Tray установлен и запущен.\n\nИконка-батарейка появилась в трее рядом с часами. Нажмите на неё, чтобы увидеть устройства и настройки.",
                "Battery Tray is installed and running.\n\nThe battery icon is now in the tray next to the clock. Click it to see your devices and settings.",
            ),
            false,
        );
    }
    Ok(())
}

pub fn uninstall(interactive: bool) {
    if interactive
        && ask(t("Удалить Battery Tray с этого компьютера?", "Uninstall Battery Tray from this PC?"), MB_YESNO | MB_ICONQUESTION)
            != IDYES
    {
        return;
    }
    close_running();
    let _ = autostart::set(false);
    if let Some(lnk) = shortcut_path() {
        let _ = std::fs::remove_file(lnk);
    }
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY);

    // A running exe cannot delete itself: let a detached cmd remove the folder after we exit.
    let dir = install_dir();
    let running_from_dir = std::env::current_exe().map(|p| p.starts_with(&dir)).unwrap_or(false);
    if running_from_dir {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "ping", "-n", "3", "127.0.0.1", ">nul", "&", "rmdir", "/s", "/q"])
            .arg(&dir)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    } else {
        let _ = std::fs::remove_dir_all(&dir);
    }
    if interactive {
        info(t("Battery Tray удалён.", "Battery Tray has been uninstalled."), false);
    }
}

/// Ask a running instance (installed or not) to quit, and wait for it.
fn close_running() {
    unsafe {
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Ok(hwnd) = FindWindowW(w!("BatteryTrayWindow"), PCWSTR::null()) {
            if hwnd.is_invalid() || Instant::now() > deadline {
                break;
            }
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

fn register_uninstall(exe: &Path) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINSTALL_KEY)?;
    let exe_s = exe.display().to_string();
    k.set_value("DisplayName", &TITLE)?;
    k.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
    k.set_value("Publisher", &"Battery Tray")?;
    k.set_value("DisplayIcon", &exe_s)?;
    k.set_value("InstallLocation", &install_dir().display().to_string())?;
    k.set_value("UninstallString", &format!("\"{exe_s}\" --uninstall"))?;
    k.set_value("QuietUninstallString", &format!("\"{exe_s}\" --uninstall --quiet"))?;
    k.set_value("NoModify", &1u32)?;
    k.set_value("NoRepair", &1u32)?;
    let kb = std::fs::metadata(exe).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    k.set_value("EstimatedSize", &kb)?;
    Ok(())
}

fn create_shortcut(exe: &Path) -> windows::core::Result<()> {
    let Some(lnk) = shortcut_path() else { return Ok(()) };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetDescription(&HSTRING::from(t(
            "Заряд беспроводных наушников, мышей и геймпадов в трее",
            "Battery level of wireless headsets, mice and controllers in the tray",
        )))?;
        if let Some(d) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?;
        }
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true)?;
    }
    Ok(())
}

/// Windows 11 hides new tray icons under "^". Show ours on the taskbar (per-user setting
/// HKCU\Control Panel\NotifyIconSettings\<id>\IsPromoted), once the icon has been registered.
fn pin_tray_icon(exe: &Path) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(500));
        let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(r"Control Panel\NotifyIconSettings", KEY_READ)
        else {
            return;
        };
        for name in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey_with_flags(&name, KEY_READ | KEY_WRITE) else { continue };
            let path: String = k.get_value("ExecutablePath").unwrap_or_default();
            if same_path(Path::new(&path), exe) {
                if k.get_value::<u32, _>("IsPromoted").is_err() {
                    let _ = k.set_value("IsPromoted", &1u32);
                }
                return;
            }
        }
    }
}
