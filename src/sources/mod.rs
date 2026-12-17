//! Battery sources. Each source returns what it could read; `poll` merges them.
//!
//! HID dongles work the same on every platform (hidapi). The rest comes from the OS:
//! PnP + BLE GATT on Windows, `system_profiler`/IORegistry on macOS, UPower on Linux.

pub mod hid;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use crate::model::Reading;

pub trait Source: Send {
    /// `known` = lower-case names already reported by sources polled earlier.
    fn poll(&mut self, known: &[String]) -> Vec<Reading>;
}

/// Long-lived state of all sources (HID handle cache etc.). Lives on the polling thread.
pub struct Sources {
    list: Vec<Box<dyn Source>>,
}

impl Sources {
    /// Sources in priority order: vendor HID protocols are the most precise, so they go first.
    pub fn new() -> Self {
        let mut list: Vec<Box<dyn Source>> = vec![Box::new(hid::HidSource::new())];
        list.extend(platform());
        Sources { list }
    }

    pub fn poll(&mut self) -> Vec<Reading> {
        let mut out: Vec<Reading> = Vec::new();
        for source in self.list.iter_mut() {
            let known: Vec<String> = out.iter().map(|r| r.name.to_lowercase()).collect();
            merge(&mut out, source.poll(&known));
        }
        out.sort_by_cached_key(|r| r.name.to_lowercase());
        out
    }
}

#[cfg(windows)]
fn platform() -> Vec<Box<dyn Source>> {
    windows::sources()
}

#[cfg(target_os = "macos")]
fn platform() -> Vec<Box<dyn Source>> {
    vec![Box::new(macos::Bluetooth)]
}

#[cfg(target_os = "linux")]
fn platform() -> Vec<Box<dyn Source>> {
    vec![Box::new(linux::UPower)]
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn platform() -> Vec<Box<dyn Source>> {
    Vec::new()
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
