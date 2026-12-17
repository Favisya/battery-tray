//! Linux: UPower (`org.freedesktop.UPower` on the system bus), the service KDE, GNOME and other
//! desktops use for their own battery widgets. It already collects:
//! - kernel `power_supply` devices: Logitech HID++ (hid-logitech-hidpp), Sony and Nintendo
//!   controllers, Xbox controllers with xpadneo, Wacom tablets...;
//! - BlueZ battery reports: BLE Battery Service and HFP headsets.

use super::Source;
use crate::model::Reading;
use zbus::{Connection, OwnedObjectPath, Proxy};

const SERVICE: &str = "org.freedesktop.UPower";
const LINE_POWER: u32 = 1;
const CHARGING: u32 = 1;
const STATE_UNKNOWN: u32 = 0;

pub struct UPower;

impl Source for UPower {
    fn poll(&mut self, _known: &[String]) -> Vec<Reading> {
        zbus::block_on(devices()).unwrap_or_default()
    }
}

async fn devices() -> zbus::Result<Vec<Reading>> {
    let conn = Connection::system().await?;
    let upower = Proxy::new(&conn, SERVICE, "/org/freedesktop/UPower", SERVICE).await?;
    let paths: Vec<OwnedObjectPath> = upower.call("EnumerateDevices", &()).await?;
    let mut out = Vec::new();
    for path in paths {
        if let Ok(Some(r)) = device(&conn, path).await {
            out.push(r);
        }
    }
    Ok(out)
}

async fn device(conn: &Connection, path: OwnedObjectPath) -> zbus::Result<Option<Reading>> {
    let dev = Proxy::new(conn, SERVICE, path, "org.freedesktop.UPower.Device").await?;
    // The laptop battery, line power and UPS power the computer itself, not a peripheral.
    let kind: u32 = dev.get_property("Type").await?;
    if dev.get_property::<bool>("PowerSupply").await? || kind == LINE_POWER {
        return Ok(None);
    }
    if !dev.get_property::<bool>("IsPresent").await.unwrap_or(true) {
        return Ok(None);
    }
    let percent: f64 = dev.get_property("Percentage").await?;
    let state: u32 = dev.get_property("State").await.unwrap_or(STATE_UNKNOWN);
    let model: String = dev.get_property("Model").await.unwrap_or_default();
    let name = if model.trim().is_empty() {
        let vendor: String = dev.get_property("Vendor").await.unwrap_or_default();
        if vendor.trim().is_empty() {
            "Wireless device".to_string()
        } else {
            vendor
        }
    } else {
        model
    };
    let charging = (state != STATE_UNKNOWN).then_some(state == CHARGING);
    Ok(Some(Reading::new(
        name,
        percent.round().clamp(0.0, 100.0) as u8,
        charging,
        "UPower",
    )))
}
