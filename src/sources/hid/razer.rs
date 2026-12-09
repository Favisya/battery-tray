//! Razer mice/keyboards/headsets with the Razer 90-byte feature-report protocol
//! (the protocol used by Synapse; documented by the openrazer project).
//! Battery: command class 0x07, id 0x80 (level 0..255), 0x84 (charging).

use super::{product_name, Driver};
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::collections::HashMap;
use std::ffi::CString;
use std::thread::sleep;
use std::time::Duration;

const VID: u16 = 0x1532;
const LEN: usize = 90;
/// Transaction ids used by different device generations.
const TIDS: [u8; 3] = [0x1F, 0x3F, 0xFF];

#[derive(Default)]
pub struct Razer {
    /// Working (interface path, transaction id) per PID, found on a previous poll.
    known: HashMap<u16, (CString, u8)>,
}

impl Driver for Razer {
    fn supports(&self, vid: u16, _pid: u16) -> bool {
        vid == VID
    }

    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading> {
        let pid = ifaces[0].product_id();
        let name = product_name(ifaces, "Razer device");

        if let Some((path, tid)) = self.known.get(&pid).cloned() {
            if let Ok(dev) = api.open_path(&path) {
                match battery(&dev, tid) {
                    Answer::Level(l, c) => return vec![Reading::new(name, l, c, "Razer HID")],
                    Answer::Offline => return vec![],
                    Answer::NoAnswer => {}
                }
            }
            self.known.remove(&pid);
        }

        // Interface 0 is the usual control interface; try it first, then the rest.
        let mut cands: Vec<&&DeviceInfo> = ifaces.iter().collect();
        cands.sort_by_key(|d| (d.interface_number() != 0, d.interface_number()));
        cands.dedup_by_key(|d| d.path().to_owned());
        for d in cands {
            let Ok(dev) = api.open_path(d.path()) else { continue };
            for tid in TIDS {
                match battery(&dev, tid) {
                    Answer::Level(l, c) => {
                        self.known.insert(pid, (d.path().to_owned(), tid));
                        return vec![Reading::new(name, l, c, "Razer HID")];
                    }
                    // A wrong transaction id can also yield an error status: keep trying,
                    // and don't cache anything until a real level comes back.
                    Answer::Offline | Answer::NoAnswer => {}
                }
            }
        }
        vec![]
    }
}

enum Answer {
    Level(u8, Option<bool>),
    /// Device understood the command but has no battery data now (asleep / off / wired-only).
    Offline,
    NoAnswer,
}

fn battery(dev: &HidDevice, tid: u8) -> Answer {
    let r = match query(dev, tid, 0x07, 0x80, 0x02) {
        Some(Ok(r)) => r,
        Some(Err(())) => return Answer::Offline,
        None => return Answer::NoAnswer,
    };
    let raw = r[9] as u32; // arguments[1]
    let level = ((raw * 100 + 127) / 255) as u8;
    if raw == 0 {
        return Answer::Offline; // dongle answers 0 while the mouse is off
    }
    let charging = match query(dev, tid, 0x07, 0x84, 0x02) {
        Some(Ok(c)) => Some(c[9] == 1),
        _ => None,
    };
    Answer::Level(level, charging)
}

/// None = no valid reply at all; Some(Err) = device replied "failure/not supported/timeout".
fn query(dev: &HidDevice, tid: u8, class: u8, id: u8, size: u8) -> Option<Result<[u8; LEN], ()>> {
    let mut req = [0u8; LEN + 1]; // [report id 0] + 90 bytes
    {
        let r = &mut req[1..];
        r[1] = tid;
        r[5] = size;
        r[6] = class;
        r[7] = id;
        r[88] = r[2..88].iter().fold(0, |a, b| a ^ b);
    }
    for attempt in 0..6 {
        if attempt == 0 || attempt == 3 {
            dev.send_feature_report(&req).ok()?;
        }
        sleep(Duration::from_millis(if attempt == 0 { 40 } else { 80 }));
        let mut resp = [0u8; LEN + 1];
        let n = dev.get_feature_report(&mut resp).ok()?;
        if n < LEN {
            return None;
        }
        // hidapi on Windows keeps the report id byte at [0].
        let mut r = [0u8; LEN];
        r.copy_from_slice(&resp[n - LEN..n]);
        if r[6] != class || r[7] != id {
            if r[0] == 0x01 || r[0] == 0x00 {
                continue; // busy / not yet answered
            }
            return None;
        }
        match r[0] {
            0x02 => return Some(Ok(r)),           // success
            0x01 | 0x00 => continue,              // busy
            0x03 | 0x04 | 0x05 => return Some(Err(())), // failure, timeout, not supported
            _ => return None,
        }
    }
    None
}
