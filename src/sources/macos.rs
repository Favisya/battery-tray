//! macOS: Bluetooth devices whose battery macOS itself reads.
//!
//! 1. `system_profiler SPBluetoothDataType -json`: the names from Bluetooth settings and the
//!    levels shown there (AirPods and Beats with left/right/case, Magic Mouse/Keyboard/Trackpad,
//!    many third-party headsets).
//! 2. IORegistry entries with a `BatteryPercent` key (`ioreg -a -r -k BatteryPercent`): Bluetooth
//!    HID devices that `system_profiler` does not list with a level.
//!
//! Both are plain command-line tools that ship with macOS, so no private frameworks are used.

use super::Source;
use crate::model::Reading;
use serde_json::Value as Json;
use std::process::Command;

const SOURCE: &str = "Bluetooth (macOS)";

pub struct Bluetooth;

impl Source for Bluetooth {
    fn poll(&mut self, _known: &[String]) -> Vec<Reading> {
        let mut found = system_profiler();
        for dev in ioreg() {
            if !found
                .iter()
                .any(|f| f.address.is_some() && f.address == dev.address)
            {
                found.push(dev);
            }
        }
        found.into_iter().map(|d| d.reading).collect()
    }
}

struct Found {
    reading: Reading,
    /// Bluetooth address as lower-case hex digits only, to match the two sources.
    address: Option<String>,
}

fn normalize_address(s: &str) -> Option<String> {
    let hex: String = s
        .chars()
        .filter(char::is_ascii_hexdigit)
        .collect::<String>()
        .to_lowercase();
    (hex.len() == 12).then_some(hex)
}

fn run(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new(cmd).args(args).output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn system_profiler() -> Vec<Found> {
    let Some(json) = run(
        "/usr/sbin/system_profiler",
        &["SPBluetoothDataType", "-json"],
    ) else {
        return vec![];
    };
    let Ok(root) = serde_json::from_slice::<Json>(&json) else {
        return vec![];
    };
    let controllers = root["SPBluetoothDataType"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for controller in &controllers {
        // [{ "AirPods Pro": { "device_batteryLevelLeft": "80%", ... } }, ...]
        let Some(devices) = controller["device_connected"].as_array() else {
            continue;
        };
        for (name, props) in devices.iter().filter_map(Json::as_object).flatten() {
            let Some(level) = profiler_level(props) else {
                continue;
            };
            out.push(Found {
                reading: Reading::new(name.as_str(), level, None, SOURCE),
                address: props["device_address"].as_str().and_then(normalize_address),
            });
        }
    }
    out
}

/// Main battery if the device has one, else the earbud that will run out first.
fn profiler_level(props: &Json) -> Option<u8> {
    let pct = |key: &str| {
        props[key]
            .as_str()?
            .trim()
            .trim_end_matches('%')
            .parse::<u8>()
            .ok()
    };
    pct("device_batteryLevelMain").or_else(|| {
        let buds = [
            pct("device_batteryLevelLeft"),
            pct("device_batteryLevelRight"),
        ];
        buds.into_iter().flatten().min()
    })
}

fn ioreg() -> Vec<Found> {
    let Some(xml) = run("/usr/sbin/ioreg", &["-a", "-r", "-k", "BatteryPercent"]) else {
        return vec![];
    };
    let Ok(plist::Value::Array(entries)) = plist::Value::from_reader_xml(xml.as_slice()) else {
        return vec![];
    };
    entries
        .iter()
        .filter_map(plist::Value::as_dictionary)
        .filter_map(|d| {
            let level = d.get("BatteryPercent")?.as_signed_integer()?;
            let name = d.get("Product")?.as_string()?;
            if !(0..=100).contains(&level) || name.trim().is_empty() {
                return None;
            }
            Some(Found {
                reading: Reading::new(name, level as u8, None, SOURCE),
                address: d
                    .get("DeviceAddress")
                    .and_then(plist::Value::as_string)
                    .and_then(normalize_address),
            })
        })
        .collect()
}
