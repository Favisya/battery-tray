//! Battery sources. Each source returns what it could read; `poll` merges them.

pub mod gatt;
pub mod hid;
pub mod pnp;

use crate::model::Reading;

/// Long-lived state of all sources (HID handle cache etc.). Lives on the worker thread.
pub struct Sources {
    hid: hid::HidSource,
}

impl Sources {
    pub fn new() -> Self {
        Sources { hid: hid::HidSource::new() }
    }

    pub fn poll(&mut self) -> Vec<Reading> {
        let mut out: Vec<Reading> = Vec::new();

        // 1. HID dongles (vendor protocols): most precise, go first.
        merge(&mut out, self.hid.poll());
        // 2. Windows' own Bluetooth battery property (classic BT HFP + BLE that Windows reads itself).
        merge(&mut out, pnp::poll());
        // 3. BLE GATT Battery Service for connected LE devices Windows did not already report.
        let known: Vec<String> = out.iter().map(|r| r.name.to_lowercase()).collect();
        merge(&mut out, gatt::poll(&known));

        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }
}

/// Add readings, skipping devices whose name is already present.
fn merge(out: &mut Vec<Reading>, new: Vec<Reading>) {
    for r in new {
        let key = r.name.to_lowercase();
        if !out.iter().any(|o| o.name.to_lowercase() == key) {
            out.push(r);
        }
    }
}
