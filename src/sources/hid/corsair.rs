//! Corsair VOID / VOID PRO / VOID RGB Elite wireless headsets (protocol as used by HeadsetControl).
//! Not tested on real hardware by the author of this tool: experimental.

use super::{product_name, Driver};
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi};

const VID: u16 = 0x1B1C;
const PIDS: &[u16] = &[0x0A0C, 0x0A14, 0x0A16, 0x0A17, 0x0A1A, 0x0A51, 0x0A55, 0x1B23, 0x1B27, 0x1B2A];

pub struct Corsair;

impl Driver for Corsair {
    fn supports(&self, vid: u16, pid: u16) -> bool {
        vid == VID && PIDS.contains(&pid)
    }

    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading> {
        let name = product_name(ifaces, "Corsair headset");
        for d in ifaces.iter().filter(|d| d.usage_page() >= 0xFF00) {
            let Ok(dev) = api.open_path(d.path()) else { continue };
            if dev.write(&[0xC9, 0x64]).is_err() {
                continue;
            }
            let mut buf = [0u8; 64];
            let Ok(n) = dev.read_timeout(&mut buf, 1000) else { continue };
            if n < 5 {
                continue;
            }
            // byte 4: 0 = disconnected, 1 = normal, 2 = low, 4/5 = charging/full
            if buf[4] == 0 {
                return vec![];
            }
            let level = (buf[2] & 0x7F).min(100); // bit 7 = mic boom up
            return vec![Reading::new(name, level, Some(matches!(buf[4], 4 | 5)), "Corsair HID")];
        }
        vec![]
    }
}
