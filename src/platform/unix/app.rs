//! Tray state and what happens on a new poll result or a menu click (macOS and Linux).

use super::{autostart, notify};
use crate::i18n::t;
use crate::icon;
use crate::model::Reading;
use crate::tray::{self, LowBatteryAlerts};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const ID_REFRESH: &str = "refresh";
const ID_AUTOSTART: &str = "autostart";
const ID_QUIT: &str = "quit";

/// Icon bitmap size. The menu bar and panels scale it down to their own height,
/// so a bigger bitmap stays sharp on HiDPI screens.
const ICON_PX: i32 = 64;

pub enum Event {
    Updated(Vec<Reading>),
    Menu(MenuId),
}

#[derive(PartialEq)]
pub enum Flow {
    Continue,
    Exit,
}

/// Delivers an event to the event loop from any thread.
pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

pub struct App {
    sink: Sink,
    tray: Option<TrayIcon>,
    readings: Option<Vec<Reading>>,
    alerts: LowBatteryAlerts,
    refresh: Option<Sender<()>>,
}

impl App {
    pub fn new(sink: Sink) -> Self {
        App {
            sink,
            tray: None,
            readings: None,
            alerts: LowBatteryAlerts::new(),
            refresh: None,
        }
    }

    /// Shows the icon and starts polling. On macOS call it only once the event loop runs.
    pub fn start(&mut self) {
        let sink = self.sink.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| sink(Event::Menu(e.id)))));

        let mut builder = TrayIconBuilder::new()
            .with_tooltip(tray::tooltip(None))
            .with_menu(Box::new(self.menu()));
        // KDE shows the title as the tooltip header. On macOS it would be text in the menu bar.
        if cfg!(target_os = "linux") {
            builder = builder.with_title("Battery Tray");
        }
        if let Some(icon) = render(None, false) {
            builder = builder.with_icon(icon);
        }
        match builder.build() {
            Ok(tray) => self.tray = Some(tray),
            // Typically GNOME without the AppIndicator extension: nothing hosts tray icons.
            Err(e) => eprintln!("battery-tray: cannot create the tray icon: {e}"),
        }

        let sink = self.sink.clone();
        self.refresh = Some(tray::spawn_poller(move |r| sink(Event::Updated(r))));
    }

    pub fn handle(&mut self, event: Event) -> Flow {
        match event {
            Event::Updated(readings) => self.update(readings),
            Event::Menu(id) => return self.command(id.as_ref()),
        }
        Flow::Continue
    }

    fn update(&mut self, readings: Vec<Reading>) {
        let shown = tray::shown(&readings);
        let icon = render(
            shown.map(|r| r.level),
            shown.is_some_and(|r| r.charging == Some(true)),
        );
        let low = self.alerts.check(&readings);
        self.readings = Some(readings);
        if let Some(tray) = &self.tray {
            let _ = tray.set_icon(icon);
            let _ = tray.set_tooltip(Some(tray::tooltip(self.readings.as_deref())));
        }
        self.refresh_menu();
        if !low.is_empty() {
            notify::show(tray::low_battery_title(), &low.join("\n"));
        }
    }

    fn command(&mut self, id: &str) -> Flow {
        match id {
            ID_REFRESH => {
                if let Some(tx) = &self.refresh {
                    let _ = tx.send(());
                }
            }
            ID_AUTOSTART => {
                if let Err(e) = autostart::set(!autostart::is_enabled()) {
                    notify::show(
                        autostart_text(),
                        &format!("{}: {e}", tray::autostart_failed()),
                    );
                }
                self.refresh_menu();
            }
            ID_QUIT => return Flow::Exit,
            _ => {}
        }
        Flow::Continue
    }

    fn refresh_menu(&self) {
        if let Some(tray) = &self.tray {
            tray.set_menu(Some(Box::new(self.menu())));
        }
    }

    fn menu(&self) -> Menu {
        let menu = Menu::new();
        let readings = self.readings.as_deref();
        if let Some(text) = tray::placeholder(readings) {
            let _ = menu.append(&MenuItem::new(text, false, None));
        }
        for r in readings.unwrap_or_default() {
            let _ = menu.append(&MenuItem::new(
                format!("{}   ({})", r.label(), r.source),
                true,
                None,
            ));
        }
        let _ = menu.append_items(&[
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(ID_REFRESH, t("Обновить", "Refresh"), true, None),
            &CheckMenuItem::with_id(
                ID_AUTOSTART,
                autostart_text(),
                true,
                autostart::is_enabled(),
                None,
            ),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(ID_QUIT, t("Выход", "Quit"), true, None),
        ]);
        menu
    }
}

fn autostart_text() -> &'static str {
    t("Запускать при входе в систему", "Open at login")
}

fn render(level: Option<u8>, charging: bool) -> Option<Icon> {
    let px = icon::render(ICON_PX, level, charging)?;
    Icon::from_rgba(icon::to_rgba(&px), ICON_PX as u32, ICON_PX as u32).ok()
}
