#![windows_subsystem = "windows"]
//! Battery Tray: battery level of wireless headsets, mice and controllers in the Windows tray.

mod autostart;
mod i18n;
mod icon;
mod install;
mod model;
mod sources;

use i18n::t;
use model::Reading;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const POLL_EVERY: Duration = Duration::from_secs(5 * 60);
const LOW: u8 = 20;
/// Hysteresis: a device must go above this before it can warn again.
const LOW_RESET: u8 = 25;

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
    /// Devices already warned about (low battery).
    warned: Vec<String>,
}
static UI: Mutex<Ui> = Mutex::new(Ui { icon: None, warned: Vec::new() });

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // `battery-tray --dump <file>`: poll once, write results to a file, exit (for diagnostics).
    if let Some(pos) = args.iter().position(|a| a == "--dump") {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let r = sources::Sources::new().poll();
        let text: String = r.iter().map(|r| format!("{} [{}]\r\n", r.label(), r.source)).collect();
        let text = if text.is_empty() { "no devices\r\n".to_string() } else { text };
        match args.get(pos + 1) {
            Some(f) => { let _ = std::fs::write(f, text); }
            None => print!("{text}"),
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--write-ico") {
        icon::write_ico(args.get(pos + 1).map(String::as_str).unwrap_or("icon.ico"));
        return;
    }
    // Dev: `--render out.bmp <size> <level|none> [charging]` — one tray icon as a BMP.
    if let Some(pos) = args.iter().position(|a| a == "--render") {
        let get = |i: usize| args.get(pos + i).map(String::as_str).unwrap_or("");
        let size: i32 = get(2).parse().unwrap_or(64);
        let level = get(3).parse::<u8>().ok();
        icon::render_bmp(get(1), size, level, get(4) == "charging");
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--preview") {
        icon::preview(args.get(pos + 1).map(String::as_str).unwrap_or("preview.bmp"));
        return;
    }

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
    let (tx, rx) = channel::<()>();
    let _ = REFRESH.set(tx);
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut src = sources::Sources::new();
        loop {
            let r = src.poll();
            *READINGS.lock().unwrap() = Some(r);
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_UPDATED, WPARAM(0), LPARAM(0));
            }
            match rx.recv_timeout(POLL_EVERY) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => while rx.try_recv().is_ok() {},
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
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
    match current() {
        None => format!("Battery Tray: {}", t("опрос устройств…", "checking devices…")),
        Some(r) if r.is_empty() => format!("Battery Tray: {}", t("нет устройств с данными о заряде", "no devices report battery")),
        Some(r) => {
            let s = r.iter().map(Reading::label).collect::<Vec<_>>().join("\n");
            if s.encode_utf16().count() > 127 {
                // szTip is limited to 128 chars: fall back to short names.
                r.iter()
                    .map(|x| format!("{}: {}%", x.name.chars().take(14).collect::<String>(), x.level))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                s
            }
        }
    }
}

fn on_updated(hwnd: HWND) {
    let readings = current().unwrap_or_default();
    // Icon shows the weakest device that is not charging (or the weakest charging one if all charge).
    let shown = readings.iter().filter(|r| r.charging != Some(true)).min_by_key(|r| r.level)
        .or_else(|| readings.iter().min_by_key(|r| r.level));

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

    // Low-battery notifications, once per device until it recovers above LOW_RESET.
    let mut low = Vec::new();
    for r in &readings {
        if r.level < LOW && r.charging != Some(true) {
            if !ui.warned.contains(&r.name) {
                ui.warned.push(r.name.clone());
                low.push(format!("{}: {}%", r.name, r.level));
            }
        } else if r.level > LOW_RESET || r.charging == Some(true) {
            ui.warned.retain(|n| n != &r.name);
        }
    }
    drop(ui);
    if !low.is_empty() {
        let mut nid = base_nid(hwnd);
        nid.uFlags = NIF_INFO;
        nid.szInfoTitle = wide(t("Низкий заряд", "Low battery"));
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
        match current() {
            None => {
                let s = to_w(t("Опрос устройств…", "Checking devices…"));
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, ID_DEVICE, PCWSTR(s.as_ptr()));
            }
            Some(r) if r.is_empty() => {
                let s = to_w(t("Нет устройств с данными о заряде", "No devices report battery"));
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, ID_DEVICE, PCWSTR(s.as_ptr()));
            }
            Some(r) => {
                for (i, d) in r.iter().enumerate() {
                    let s = to_w(&format!("{}\t{}", d.label(), d.source));
                    let _ = AppendMenuW(menu, MF_STRING, ID_DEVICE + i, PCWSTR(s.as_ptr()));
                }
            }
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
                nid.szInfo = wide(&format!("{}: {e}", t("Не удалось изменить автозапуск", "Could not change autostart")));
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
