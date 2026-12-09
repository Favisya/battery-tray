//! HyperX wireless headsets. Protocols follow the HeadsetControl project (lib/devices/hyperx_*.hpp).
//! Not tested on real hardware by the author of this tool: experimental.

use super::{product_name, Driver};
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::collections::HashMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

const KINGSTON: u16 = 0x0951;
const HP: u16 = 0x03F0;

#[derive(Clone, Copy, PartialEq)]
enum Model {
    /// Cloud Flight: `21 FF 05`, reply = voltage in bytes 3..4.
    Flight,
    /// Cloud Alpha Wireless: 31-byte `21 BB <cmd>` packets, value in byte 3.
    AlphaWireless,
    /// Cloud II Wireless (HP ids): `06 FF BB <cmd>`, level byte 7, charging byte 4.
    Cloud2Hp,
    /// Cloud II Wireless (Kingston id): long 62-byte request, reply `0B ?? BB <cmd>`.
    Cloud2Kingston,
    /// Cloud Alpha 2 Wireless base station: `50 02` -> `51 02 <level> <charging>`.
    Alpha2Wireless,
}

fn model(vid: u16, pid: u16) -> Option<Model> {
    Some(match (vid, pid) {
        (KINGSTON, 0x16C4 | 0x1723) => Model::Flight,
        (HP, 0x098D) => Model::AlphaWireless,
        (HP, 0x0696 | 0x018B) => Model::Cloud2Hp,
        (KINGSTON, 0x1718) => Model::Cloud2Kingston,
        (HP, 0x08BE) => Model::Alpha2Wireless,
        _ => return None,
    })
}

#[derive(Default)]
pub struct HyperX {
    /// Last level seen per PID (Cloud Flight reports no level while charging).
    last: HashMap<u16, u8>,
}

impl Driver for HyperX {
    fn supports(&self, vid: u16, pid: u16) -> bool {
        model(vid, pid).is_some()
    }

    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading> {
        let (vid, pid) = (ifaces[0].vendor_id(), ifaces[0].product_id());
        let Some(m) = model(vid, pid) else { return vec![] };
        let name = product_name(ifaces, "HyperX headset");

        // Preferred collection first (as in HeadsetControl), then any other vendor collection.
        let preferred = |d: &&&DeviceInfo| match m {
            Model::Cloud2Hp => d.usage_page() == 0xFF90 && d.usage() == 0x0303,
            Model::Alpha2Wireless => d.usage_page() == 0xFF13 && d.usage() == 0xFF00,
            _ => false,
        };
        let mut cands: Vec<&&DeviceInfo> = ifaces.iter().filter(|d| d.usage_page() >= 0xFF00).collect();
        cands.sort_by_key(|d| !preferred(d));

        for d in cands {
            let Ok(dev) = api.open_path(d.path()) else { continue };
            let res = match m {
                Model::Flight => flight(&dev),
                Model::AlphaWireless => alpha_wireless(&dev),
                Model::Cloud2Hp => cloud2_hp(&dev),
                Model::Cloud2Kingston => cloud2_kingston(&dev),
                Model::Alpha2Wireless => alpha2_wireless(&dev),
            };
            match res {
                Res::Level(l, c) => {
                    self.last.insert(pid, l);
                    return vec![Reading::new(name, l, c, "HyperX HID")];
                }
                Res::ChargingUnknownLevel => {
                    return match self.last.get(&pid) {
                        Some(&l) => vec![Reading::new(name, l, Some(true), "HyperX HID")],
                        None => vec![],
                    };
                }
                Res::Offline => return vec![],
                Res::NoAnswer => {}
            }
        }
        vec![]
    }
}

enum Res {
    Level(u8, Option<bool>),
    ChargingUnknownLevel,
    Offline,
    NoAnswer,
}

/// Write `req` padded to `len`, then read replies until `ok(reply)` or timeout.
fn query(dev: &HidDevice, req: &[u8], len: usize, timeout_ms: u64, ok: impl Fn(&[u8]) -> bool) -> Option<[u8; 64]> {
    let mut buf = req.to_vec();
    buf.resize(len, 0);
    dev.write(&buf).ok()?;
    let end = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let mut r = [0u8; 64];
        let n = dev.read_timeout(&mut r, left.as_millis() as i32).ok()?;
        if n > 0 && ok(&r[..n]) {
            return Some(r);
        }
    }
}

fn flight(dev: &HidDevice) -> Res {
    let Some(r) = query(dev, &[0x21, 0xFF, 0x05], 20, 2000, |r| r.len() == 15 || r.len() == 20) else {
        return Res::NoAnswer;
    };
    let mv = u16::from_be_bytes([r[3], r[4]]);
    if mv > 0x100B {
        return Res::ChargingUnknownLevel;
    }
    let v = mv as f64;
    let level = if mv <= 3648 {
        0.00125 * v
    } else if mv > 3975 {
        100.0
    } else {
        0.00000002547505 * v.powi(4) - 0.0003900299 * v.powi(3) + 2.238321 * v.powi(2) - 5706.256 * v + 5452299.0
    };
    Res::Level(level.round().clamp(0.0, 100.0) as u8, Some(false))
}

fn alpha_wireless(dev: &HidDevice) -> Res {
    let ask = |cmd: u8| query(dev, &[0x21, 0xBB, cmd], 31, 2000, move |r| r.len() > 3 && r[0] == 0x21 && r[1] == 0xBB && r[2] == cmd);
    let Some(conn) = ask(0x03) else { return Res::NoAnswer };
    if conn[3] == 0x01 {
        return Res::Offline;
    }
    let charging = ask(0x0C).map(|r| r[3] == 0x01);
    match ask(0x0B) {
        Some(r) if r[3] <= 100 => Res::Level(r[3], charging),
        _ => Res::NoAnswer,
    }
}

fn cloud2_hp(dev: &HidDevice) -> Res {
    let ask = |cmd: u8| {
        let mut b = vec![0x06, 0xFF, 0xBB, cmd];
        b.resize(52, 0);
        dev.write(&b).ok()?;
        sleep(Duration::from_millis(100));
        let end = Instant::now() + Duration::from_millis(1000);
        while Instant::now() < end {
            let mut r = [0u8; 64];
            let n = dev.read_timeout(&mut r, 200).ok()?;
            if n >= 8 && r[0] == 0x06 && r[1] == 0xFF && r[2] == 0xBB && r[3] == cmd {
                return Some(r);
            }
        }
        None
    };
    let Some(l) = ask(0x02) else { return Res::NoAnswer };
    let charging = ask(0x03).map(|r| r[4] == 1);
    if l[7] > 100 {
        return Res::NoAnswer;
    }
    Res::Level(l[7], charging)
}

fn cloud2_kingston(dev: &HidDevice) -> Res {
    let ask = |cmd: u8| {
        let mut prep = [0u8; 64];
        prep[0] = 0x06;
        let _ = dev.get_input_report(&mut prep);
        let mut b = [0u8; 62];
        b[..17].copy_from_slice(&[0x06, 0x00, 0x02, 0x00, 0x9A, 0x00, 0x00, 0x68, 0x4A, 0x8E, 0x0A, 0x00, 0x00, 0x00, 0xBB, cmd, 0x00]);
        dev.write(&b).ok()?;
        sleep(Duration::from_millis(100));
        let end = Instant::now() + Duration::from_millis(1000);
        while Instant::now() < end {
            let mut r = [0u8; 64];
            let n = dev.read_timeout(&mut r, 200).ok()?;
            if n >= 8 && r[0] == 0x0B && r[2] == 0xBB && r[3] == cmd {
                return Some(r);
            }
        }
        None
    };
    let Some(l) = ask(0x02) else { return Res::NoAnswer };
    let charging = ask(0x03).map(|r| r[4] == 1);
    if l[7] > 100 {
        return Res::NoAnswer;
    }
    Res::Level(l[7], charging)
}

fn alpha2_wireless(dev: &HidDevice) -> Res {
    let Some(conn) = query(dev, &[0x52, 0x01], 64, 1000, |r| r.len() > 2 && r[0] == 0x53 && r[1] == 0x01) else {
        return Res::NoAnswer;
    };
    if conn[2] == 0x00 {
        return Res::Offline;
    }
    match query(dev, &[0x50, 0x02], 64, 1000, |r| r.len() > 3 && r[0] == 0x51 && r[1] == 0x02) {
        Some(r) if r[2] <= 100 => Res::Level(r[2], Some(r[3] == 0x01)),
        _ => Res::NoAnswer,
    }
}
