//! ASUS ROG wireless headsets (ROG Delta II 2.4 GHz dongle and relatives).
//! Vendor collection (usage page 0xFF00), report id 0xCC, 64-byte reports. Verified on a ROG Delta II:
//!   `CC 12 09` -> `CC 12 09 00 00 <percent>`
//!   `CC 12 08` -> `CC 12 08 00 00 <1 = charging>`
//!   headset off / out of range -> `CC 12 <cmd> 00 00 FF AA`

use super::{product_name, Driver};
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::time::{Duration, Instant};

const VID: u16 = 0x0B05;
/// ROG Delta II (2.4 GHz dongle).
const PIDS: &[u16] = &[0x1AFA];

#[derive(Default)]
pub struct Asus;

impl Driver for Asus {
    fn supports(&self, vid: u16, pid: u16) -> bool {
        vid == VID && PIDS.contains(&pid)
    }

    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading> {
        let name = product_name(ifaces, "ASUS ROG headset").replace(" (2.4GHz)", "");
        for d in ifaces.iter().filter(|d| d.usage_page() == 0xFF00) {
            let Ok(dev) = api.open_path(d.path()) else { continue };
            let Some(r) = ask(&dev, 0x09) else { continue };
            if r[5] == 0xFF && r[6] == 0xAA {
                return vec![]; // headset not connected to the dongle
            }
            if !(1..=100).contains(&r[5]) {
                continue;
            }
            let charging = ask(&dev, 0x08).filter(|c| c[6] != 0xAA).map(|c| c[5] == 1);
            return vec![Reading::new(name, r[5], charging, "ASUS ROG HID")];
        }
        vec![]
    }
}

fn ask(dev: &HidDevice, cmd: u8) -> Option<[u8; 64]> {
    let mut req = [0u8; 64];
    req[..3].copy_from_slice(&[0xCC, 0x12, cmd]);
    dev.write(&req).ok()?;
    let end = Instant::now() + Duration::from_millis(1000);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let mut buf = [0u8; 64];
        let n = dev.read_timeout(&mut buf, left.as_millis() as i32).ok()?;
        if n >= 7 && buf[0] == 0xCC && buf[1] == 0x12 && buf[2] == cmd {
            return Some(buf);
        }
    }
}
