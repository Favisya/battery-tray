//! SteelSeries Arctis wireless headsets (protocols as in HeadsetControl, lib/devices/steelseries_*).
//! Not tested on real hardware by the author of this tool: experimental.

use super::{product_name, Driver};
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi};

const VID: u16 = 0x1038;

/// Arctis 7 (2017/2019), Arctis Pro: request [0x06, 0x18], byte 2 = percent.
const ARCTIS7: &[u16] = &[0x1260, 0x12AD, 0x1252, 0x1280];
/// Arctis Nova 7 family: request [0x00, 0xB0], byte 2 = level, byte 3 = status.
const NOVA7: &[u16] = &[
    0x2202, 0x2206, 0x220A, 0x223A, 0x227A, 0x22A4, // level 0..4
    0x22A1, 0x227E, 0x2258, 0x229E, 0x22AD, 0x22A9, 0x22A5, // level 0..100
];
const NOVA7_DISCRETE: &[u16] = &[0x2202, 0x2206, 0x220A, 0x223A, 0x227A, 0x22A4];

pub struct SteelSeries;

impl Driver for SteelSeries {
    fn supports(&self, vid: u16, pid: u16) -> bool {
        vid == VID && (ARCTIS7.contains(&pid) || NOVA7.contains(&pid))
    }

    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading> {
        let pid = ifaces[0].product_id();
        let name = product_name(ifaces, "SteelSeries headset");
        let nova = NOVA7.contains(&pid);
        let req: &[u8] = if nova { &[0x00, 0xB0] } else { &[0x06, 0x18] };
        // HeadsetControl uses usage page 0xFFC0 (Nova) / 0xFF43 (Arctis 7): try those first.
        let mut cands: Vec<&&DeviceInfo> = ifaces.iter().filter(|d| d.usage_page() >= 0xFF00).collect();
        cands.sort_by_key(|d| !(d.usage_page() == 0xFFC0 || d.usage_page() == 0xFF43));
        for d in cands {
            let Ok(dev) = api.open_path(d.path()) else { continue };
            if dev.write(req).is_err() {
                continue;
            }
            let mut buf = [0u8; 64];
            let Ok(n) = dev.read_timeout(&mut buf, 1000) else { continue };
            if n < 4 {
                continue;
            }
            if nova {
                if buf[3] == 0x00 {
                    return vec![]; // headset offline
                }
                let level = if NOVA7_DISCRETE.contains(&pid) { buf[2].min(4) * 25 } else { buf[2].min(100) };
                return vec![Reading::new(name, level, Some(matches!(buf[3], 1 | 2)), "SteelSeries HID")];
            } else if buf[2] <= 100 {
                return vec![Reading::new(name, buf[2], None, "SteelSeries HID")];
            }
        }
        vec![]
    }
}
