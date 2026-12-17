//! HID dongles and wired/wireless receivers with vendor battery protocols.
//!
//! To support a new vendor: add a module implementing [`Driver`] and list it in [`drivers`].
//! A driver gets all HID collections (interfaces) of one VID:PID and returns 0..n readings.

mod asus;
mod corsair;
mod hyperx;
mod logitech;
mod razer;
mod steelseries;

use super::Source;
use crate::model::Reading;
use hidapi::{DeviceInfo, HidApi};
use std::collections::BTreeMap;

pub trait Driver: Send {
    /// Cheap check by USB ids; `read` is only called for matching devices.
    fn supports(&self, vid: u16, pid: u16) -> bool;
    /// `ifaces` = every HID collection the device exposes (same VID:PID).
    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading>;
}

fn drivers() -> Vec<Box<dyn Driver>> {
    vec![
        Box::new(logitech::Logitech::default()),
        Box::new(razer::Razer::default()),
        Box::new(asus::Asus::default()),
        Box::new(steelseries::SteelSeries),
        Box::new(corsair::Corsair),
        Box::new(hyperx::HyperX::default()),
    ]
}

pub struct HidSource {
    api: Option<HidApi>,
    drivers: Vec<Box<dyn Driver>>,
}

impl HidSource {
    pub fn new() -> Self {
        let api = HidApi::new().ok();
        // macOS opens HID devices exclusively by default: the mouse or headset would stop
        // working while we talk to it.
        #[cfg(target_os = "macos")]
        if let Some(api) = &api {
            api.set_open_exclusive(false);
        }
        HidSource { api, drivers: drivers() }
    }
}

impl Source for HidSource {
    fn poll(&mut self, _known: &[String]) -> Vec<Reading> {
        let Some(api) = self.api.as_mut() else { return vec![] };
        if api.refresh_devices().is_err() {
            return vec![];
        }
        let api: &HidApi = api;
        let mut groups: BTreeMap<(u16, u16), Vec<&DeviceInfo>> = BTreeMap::new();
        for d in api.device_list() {
            groups.entry((d.vendor_id(), d.product_id())).or_default().push(d);
        }
        let mut out = Vec::new();
        for ((vid, pid), ifaces) in &groups {
            for drv in self.drivers.iter_mut() {
                if drv.supports(*vid, *pid) {
                    out.extend(drv.read(api, ifaces));
                }
            }
        }
        out
    }
}

/// Product name of a device group (first non-empty product string).
pub(crate) fn product_name(ifaces: &[&DeviceInfo], fallback: &str) -> String {
    ifaces
        .iter()
        .filter_map(|d| d.product_string())
        .map(|s| s.trim().to_string())
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}
