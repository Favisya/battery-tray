//! Windows: notification-area icon on the raw Win32 API, built-in installer, autostart via the
//! registry.

mod autostart;
mod install;

use crate::i18n::t;
use crate::icon;
use crate::model::Reading;
use crate::tray::{self, LowBatteryAlerts};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_UPDATED: u32 = WM_APP + 2;
const ID_REFRESH: usize = 1;
const ID_AUTOSTART: usize = 2;
const ID_EXIT: usize = 3;
const ID_DEVICE: usize = 100;

static READINGS: Mutex<Option<Vec<Reading>>> = Mutex::new(None);
static REFRESH: OnceLock<Sender<()>> = OnceLock::new();
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

struct Ui {
    /// Current HICON as a raw value (HICON itself is not Send).
    icon: Option<isize>,
    alerts: LowBatteryAlerts,
}
static UI: Mutex<Ui> = Mutex::new(Ui { icon: None, alerts: LowBatteryAlerts::new() });

/// Windows-only command-line switches, then the tray.
pub fn run(args: &[String]) {
    // `battery-tray --autostart on|off`: same switch as in the tray menu, for scripts.
    if let Some(pos) = args.iter().position(|a| a == "--autostart") {
        let on = args.get(pos + 1).map(|s| s == "on").unwrap_or(true);
        if let Err(e) = autostart::set(on) {
            let _ = std::fs::write(std::env::temp_dir().join("battery-tray-error.txt"), e.to_string());
            std::process::exit(1);
        }
        return;
    }

    let quiet = args.iter().any(|a| a == "--quiet");
    if args.iter().any(|a| a == "--uninstall") {
        install::uninstall(!quiet);
        return;
    }
    if args.iter().any(|a| a == "--install") {
        if let Err(e) = install::install(!quiet) {
            let _ = std::fs::write(std::env::temp_dir().join("battery-tray-error.txt"), e.to_string());
            std::process::exit(1);
        }
        return;
    }
    // Plain double-click on a downloaded exe: offer to install (or update) instead.
    if args.len() == 1 && !install::running_installed() && install::offer() {
        return;
    }

    unsafe {
        let _ = CreateMutexW(None, true, w!("Local\\BatteryTray.SingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    autostart::refresh_path();

    let hwnd = match create_window() {
        Some(h) => h,
        None => return,
    };
    add_icon(hwnd);
    start_worker(hwnd);

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn create_window() -> Option<HWND> {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = w!("BatteryTrayWindow");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let _ = TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), class, w!("Battery Tray"), WINDOW_STYLE::default(),
            0, 0, 0, 0, None, None, Some(hinst), None,
        )
        .ok()
    }
}

fn start_worker(hwnd: HWND) {
    let hwnd_raw = hwnd.0 as isize;
    let tx = tray::spawn_poller(move |r| {
        *READINGS.lock().unwrap() = Some(r);
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_UPDATED, WPARAM(0), LPARAM(0));
        }
    });
    let _ = REFRESH.set(tx);
}

fn wide<const N: usize>(s: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (i, c) in s.encode_utf16().take(N - 1).enumerate() {
        out[i] = c;
    }
    out
}

fn base_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

fn add_icon(hwnd: HWND) {
    let mut ui = UI.lock().unwrap();
    if ui.icon.is_none() {
        ui.icon = icon::make(None, false).map(|h| h.0 as isize);
    }
    let mut nid = base_nid(hwnd);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = HICON(ui.icon.unwrap_or(0) as *mut _);
    nid.szTip = wide(&tooltip());
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn current() -> Option<Vec<Reading>> {
    READINGS.lock().unwrap().clone()
}

fn tooltip() -> String {
    let readings = current();
    let s = tray::tooltip(readings.as_deref());
    match readings {
        // szTip is limited to 128 chars: fall back to short names.
        Some(r) if s.encode_utf16().count() > 127 => r
            .iter()
            .map(|x| format!("{}: {}%", x.name.chars().take(14).collect::<String>(), x.level))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => s,
    }
}

fn on_updated(hwnd: HWND) {
    let readings = current().unwrap_or_default();
    let shown = tray::shown(&readings);

    let mut ui = UI.lock().unwrap();
    let new_icon = icon::make(shown.map(|r| r.level), shown.is_some_and(|r| r.charging == Some(true)));
    let mut nid = base_nid(hwnd);
    nid.uFlags = NIF_ICON | NIF_TIP;
    nid.hIcon = new_icon.unwrap_or(HICON(ui.icon.unwrap_or(0) as *mut _));
    nid.szTip = wide(&tooltip());
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
    if let Some(n) = new_icon {
        if let Some(old) = ui.icon.replace(n.0 as isize) {
            unsafe { let _ = DestroyIcon(HICON(old as *mut _)); }
        }
    }

    let low = ui.alerts.check(&readings);
    drop(ui);
    if !low.is_empty() {
        let mut nid = base_nid(hwnd);
        nid.uFlags = NIF_INFO;
        nid.szInfoTitle = wide(tray::low_battery_title());
        nid.szInfo = wide(&low.join("\n"));
        nid.dwInfoFlags = NIIF_WARNING;
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let to_w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let readings = current();
        if let Some(text) = tray::placeholder(readings.as_deref()) {
            let s = to_w(text);
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, ID_DEVICE, PCWSTR(s.as_ptr()));
        }
        for (i, d) in readings.iter().flatten().enumerate() {
            let s = to_w(&format!("{}\t{}", d.label(), d.source));
            let _ = AppendMenuW(menu, MF_STRING, ID_DEVICE + i, PCWSTR(s.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let refresh_s = to_w(t("Обновить", "Refresh"));
        let auto_s = to_w(t("Автозапуск при входе в Windows", "Start with Windows"));
        let exit_s = to_w(t("Выход", "Exit"));
        let _ = AppendMenuW(menu, MF_STRING, ID_REFRESH, PCWSTR(refresh_s.as_ptr()));
        let auto = if autostart::is_enabled() { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, MF_STRING | auto, ID_AUTOSTART, PCWSTR(auto_s.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_EXIT, PCWSTR(exit_s.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x, pt.y, None, hwnd, None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        command(hwnd, cmd.0 as usize);
    }
}

fn command(hwnd: HWND, id: usize) {
    match id {
        ID_REFRESH => refresh(),
        ID_AUTOSTART => {
            let on = !autostart::is_enabled();
            if let Err(e) = autostart::set(on) {
                let mut nid = base_nid(hwnd);
                nid.uFlags = NIF_INFO;
                nid.szInfoTitle = wide(t("Автозапуск", "Start with Windows"));
                nid.szInfo = wide(&format!("{}: {e}", tray::autostart_failed()));
                nid.dwInfoFlags = NIIF_ERROR;
                unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &nid); }
            }
        }
        ID_EXIT => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        _ => {}
    }
}

fn refresh() {
    if let Some(tx) = REFRESH.get() {
        let _ = tx.send(());
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            match lp.0 as u32 {
                WM_LBUTTONUP | WM_RBUTTONUP => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_UPDATED => {
            on_updated(hwnd);
            LRESULT(0)
        }
        WM_COMMAND => {
            command(hwnd, wp.0 & 0xFFFF);
            LRESULT(0)
        }
        WM_DESTROY => {
            let nid = base_nid(hwnd);
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            PostQuitMessage(0);
            LRESULT(0)
        }
        m if Some(&m) == TASKBAR_CREATED.get() => {
            // Explorer restarted: put the icon back.
            add_icon(hwnd);
            on_updated(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
