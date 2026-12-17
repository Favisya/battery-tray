//! Tray logic shared by every platform: the polling thread, which device the icon shows,
//! tooltip and menu texts, low-battery alerts. Drawing the tray itself is in `platform`.

use crate::i18n::t;
use crate::model::Reading;
use crate::sources::Sources;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

pub const POLL_EVERY: Duration = Duration::from_secs(5 * 60);
const LOW: u8 = 20;
/// Hysteresis: a device must go above this before it can warn again.
const LOW_RESET: u8 = 25;

/// Polls all sources on a background thread every [`POLL_EVERY`] and hands each result to
/// `publish`. Sending `()` to the returned sender polls right away.
pub fn spawn_poller(publish: impl Fn(Vec<Reading>) + Send + 'static) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    std::thread::spawn(move || {
        let mut sources = Sources::new();
        loop {
            publish(sources.poll());
            match rx.recv_timeout(POLL_EVERY) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => while rx.try_recv().is_ok() {},
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    tx
}

/// The device the icon shows: the weakest one that is not charging,
/// or the weakest charging one if all of them charge.
pub fn shown(readings: &[Reading]) -> Option<&Reading> {
    readings
        .iter()
        .filter(|r| r.charging != Some(true))
        .min_by_key(|r| r.level)
        .or_else(|| readings.iter().min_by_key(|r| r.level))
}

/// Text instead of the device list: before the first poll, or when nothing reports a level.
pub fn placeholder(readings: Option<&[Reading]>) -> Option<&'static str> {
    match readings {
        None => Some(t("Опрос устройств…", "Checking devices…")),
        Some([]) => Some(t(
            "Нет устройств с данными о заряде",
            "No devices report battery",
        )),
        Some(_) => None,
    }
}

/// One line per device, or the placeholder.
pub fn tooltip(readings: Option<&[Reading]>) -> String {
    if let Some(p) = placeholder(readings) {
        return format!("Battery Tray: {}", p.to_lowercase());
    }
    let readings = readings.unwrap_or_default();
    readings
        .iter()
        .map(Reading::label)
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn low_battery_title() -> &'static str {
    t("Низкий заряд", "Low battery")
}

pub fn autostart_failed() -> &'static str {
    t(
        "Не удалось изменить автозапуск",
        "Could not change autostart",
    )
}

/// Low-battery warnings: once per device until it charges or recovers above [`LOW_RESET`].
#[derive(Default)]
pub struct LowBatteryAlerts {
    warned: Vec<String>,
}

impl LowBatteryAlerts {
    pub const fn new() -> Self {
        LowBatteryAlerts { warned: Vec::new() }
    }

    /// "Name: N%" lines for devices that have just gone low.
    pub fn check(&mut self, readings: &[Reading]) -> Vec<String> {
        let mut low = Vec::new();
        for r in readings {
            let charging = r.charging == Some(true);
            if r.level < LOW && !charging {
                if !self.warned.contains(&r.name) {
                    self.warned.push(r.name.clone());
                    low.push(format!("{}: {}%", r.name, r.level));
                }
            } else if r.level > LOW_RESET || charging {
                self.warned.retain(|n| n != &r.name);
            }
        }
        low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(name: &str, level: u8, charging: Option<bool>) -> Reading {
        Reading::new(name, level, charging, "test")
    }

    #[test]
    fn shows_weakest_not_charging() {
        let list = [
            r("a", 10, Some(true)),
            r("b", 40, None),
            r("c", 30, Some(false)),
        ];
        assert_eq!(shown(&list).map(|x| x.name.as_str()), Some("c"));
    }

    #[test]
    fn shows_weakest_charging_when_all_charge() {
        let list = [r("a", 50, Some(true)), r("b", 20, Some(true))];
        assert_eq!(shown(&list).map(|x| x.name.as_str()), Some("b"));
    }

    #[test]
    fn warns_once_until_recovered() {
        let mut alerts = LowBatteryAlerts::default();
        assert_eq!(alerts.check(&[r("m", 15, None)]), vec!["m: 15%"]);
        assert!(alerts.check(&[r("m", 14, None)]).is_empty());
        assert!(
            alerts.check(&[r("m", 22, None)]).is_empty(),
            "inside hysteresis"
        );
        assert!(alerts.check(&[r("m", 30, None)]).is_empty());
        assert_eq!(alerts.check(&[r("m", 10, None)]).len(), 1);
    }
}
