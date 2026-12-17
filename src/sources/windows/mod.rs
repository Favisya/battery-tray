//! Windows: the battery level Windows publishes for Bluetooth devices, plus BLE GATT.

mod gatt;
mod pnp;

use super::Source;
use crate::model::Reading;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Must be created on the thread that polls: WinRT (GATT) needs COM on that thread.
pub fn sources() -> Vec<Box<dyn Source>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    vec![Box::new(Pnp), Box::new(Gatt)]
}

/// Classic BT HFP + BLE devices that Windows reads itself.
struct Pnp;

impl Source for Pnp {
    fn poll(&mut self, _known: &[String]) -> Vec<Reading> {
        pnp::poll()
    }
}

/// BLE GATT Battery Service for connected LE devices Windows did not already report.
struct Gatt;

impl Source for Gatt {
    fn poll(&mut self, known: &[String]) -> Vec<Reading> {
        gatt::poll(known)
    }
}
