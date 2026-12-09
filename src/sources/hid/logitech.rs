//! Logitech HID++ 2.0 (Unifying, Lightspeed, Bolt receivers and directly connected devices).
//! Battery features, in order of preference:
//!   0x1004 UNIFIED_BATTERY, 0x1000 BATTERY_STATUS, 0x1001 BATTERY_VOLTAGE.
//! Name: 0x0005 DEVICE_NAME. Only long reports (0x11, 20 bytes) are used: on Windows they live
//! in their own HID collection (usage page 0xFF00, usage 0x0002).

use super::{product_name, Driver};
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const VID: u16 = 0x046D;
const SW_ID: u8 = 0x0B;
const LONG: u8 = 0x11;
const TIMEOUT: Duration = Duration::from_millis(800);

const RECEIVERS: &[u16] = &[
    0xC517, 0xC52B, 0xC52F, 0xC531, 0xC532, 0xC534, 0xC537, 0xC539, 0xC53A, 0xC53D, 0xC53F, 0xC541,
    0xC545, 0xC547, 0xC548, 0xC54D,
];

#[derive(Default)]
pub struct Logitech {
    names: HashMap<(u16, u8), String>,
}

impl Driver for Logitech {
    fn supports(&self, vid: u16, _pid: u16) -> bool {
        vid == VID
    }

    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading> {
        let Some(long) = ifaces.iter().find(|d| d.usage_page() == 0xFF00 && d.usage() == 0x0002) else {
            return vec![];
        };
        let Ok(dev) = api.open_path(long.path()) else { return vec![] };
        let pid = long.product_id();
        let product = product_name(ifaces, "Logitech");
        let is_receiver = RECEIVERS.contains(&pid) || product.to_lowercase().contains("receiver");
        let indexes: Vec<u8> = if is_receiver { (1..=6).collect() } else { vec![0xFF] };

        let mut out = Vec::new();
        for idx in indexes {
            let Some((level, charging)) = battery(&dev, idx) else { continue };
            let name = match self.names.get(&(pid, idx)) {
                Some(n) => n.clone(),
                None => {
                    let n = device_name(&dev, idx).unwrap_or_else(|| {
                        if is_receiver { format!("Logitech device {idx}") } else { product.clone() }
                    });
                    self.names.insert((pid, idx), n.clone());
                    n
                }
            };
            out.push(Reading::new(name, level, charging, "Logitech HID++"));
        }
        out
    }
}

/// HID++ 2.0 request. Returns the 16 parameter bytes of the answer.
fn call(dev: &HidDevice, idx: u8, feat: u8, func: u8, params: &[u8]) -> Option<[u8; 16]> {
    let mut req = [0u8; 20];
    req[0] = LONG;
    req[1] = idx;
    req[2] = feat;
    req[3] = (func << 4) | SW_ID;
    req[4..4 + params.len()].copy_from_slice(params);
    dev.write(&req).ok()?;
    let end = Instant::now() + TIMEOUT;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let mut r = [0u8; 20];
        let n = dev.read_timeout(&mut r, left.as_millis() as i32).ok()?;
        if n < 7 || r[1] != idx {
            continue;
        }
        // HID++ 2.0 error: [.., 0xFF, feat, func|sw, err]; HID++ 1.0 error: [.., 0x8F, feat, func|sw, err]
        if (r[2] == 0xFF || r[2] == 0x8F) && r[3] == feat && r[4] == req[3] {
            return None;
        }
        if r[2] == feat && r[3] == req[3] {
            let mut p = [0u8; 16];
            p.copy_from_slice(&r[4..20]);
            return Some(p);
        }
    }
}

/// Root feature (index 0): feature id -> feature index.
fn feature_index(dev: &HidDevice, idx: u8, id: u16) -> Option<u8> {
    let p = call(dev, idx, 0x00, 0, &id.to_be_bytes())?;
    (p[0] != 0).then_some(p[0])
}

fn battery(dev: &HidDevice, idx: u8) -> Option<(u8, Option<bool>)> {
    if let Some(f) = feature_index(dev, idx, 0x1004) {
        let p = call(dev, idx, f, 1, &[])?; // get_status
        let mut level = p[0];
        if level == 0 {
            // device only reports coarse levels
            level = match p[1] {
                l if l & 8 != 0 => 90,
                l if l & 4 != 0 => 50,
                l if l & 2 != 0 => 20,
                l if l & 1 != 0 => 5,
                _ => return None,
            };
        }
        return Some((level, Some(matches!(p[2], 1 | 2 | 4))));
    }
    if let Some(f) = feature_index(dev, idx, 0x1000) {
        let p = call(dev, idx, f, 0, &[])?;
        if p[0] == 0 || p[0] > 100 {
            return None;
        }
        return Some((p[0], Some(matches!(p[2], 1..=3))));
    }
    if let Some(f) = feature_index(dev, idx, 0x1001) {
        let p = call(dev, idx, f, 0, &[])?;
        let mv = u16::from_be_bytes([p[0], p[1]]);
        let charging = p[2] & 0x80 != 0;
        return Some((lipo_percent(mv), Some(charging)));
    }
    None
}

/// Rough Li-Po discharge curve.
fn lipo_percent(mv: u16) -> u8 {
    const CURVE: [(u16, u8); 11] = [
        (4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50),
        (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3500, 0),
    ];
    if mv >= CURVE[0].0 {
        return 100;
    }
    for w in CURVE.windows(2) {
        let ((hv, hp), (lv, lp)) = (w[0], w[1]);
        if mv >= lv {
            return lp + ((mv - lv) as u32 * (hp - lp) as u32 / (hv - lv) as u32) as u8;
        }
    }
    0
}

fn device_name(dev: &HidDevice, idx: u8) -> Option<String> {
    let f = feature_index(dev, idx, 0x0005)?;
    let len = call(dev, idx, f, 0, &[])?[0] as usize;
    let mut bytes = Vec::new();
    while bytes.len() < len {
        let p = call(dev, idx, f, 1, &[bytes.len() as u8])?;
        let take = (len - bytes.len()).min(16);
        bytes.extend_from_slice(&p[..take]);
    }
    let s = String::from_utf8_lossy(&bytes).trim_matches(char::from(0)).trim().to_string();
    (!s.is_empty()).then_some(s)
}
