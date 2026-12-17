//! Bluetooth LE: standard GATT Battery Service (0x180F) / Battery Level (0x2A19) via WinRT.

use crate::model::Reading;
use windows::core::Result;
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristicUuids, GattCommunicationStatus, GattServiceUuids,
};
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Storage::Streams::DataReader;

/// `skip` = lower-case names already reported by another source.
pub fn poll(skip: &[String]) -> Vec<Reading> {
    let mut out = Vec::new();
    let Ok(list) = connected_devices() else { return out };
    for (id, name) in list {
        if skip.contains(&name.to_lowercase()) {
            continue;
        }
        if let Ok(Some(level)) = read_level(&id) {
            out.push(Reading::new(name, level, None, "Bluetooth LE GATT"));
        }
    }
    out
}

fn connected_devices() -> Result<Vec<(windows::core::HSTRING, String)>> {
    let sel = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?;
    let infos = DeviceInformation::FindAllAsyncAqsFilter(&sel)?.get()?;
    let mut v = Vec::new();
    for di in infos {
        v.push((di.Id()?, di.Name()?.to_string()));
    }
    Ok(v)
}

fn read_level(id: &windows::core::HSTRING) -> Result<Option<u8>> {
    let dev = BluetoothLEDevice::FromIdAsync(id)?.get()?;
    let result = (|| -> Result<Option<u8>> {
        let svcs = dev
            .GetGattServicesForUuidWithCacheModeAsync(GattServiceUuids::Battery()?, BluetoothCacheMode::Cached)?
            .get()?;
        if svcs.Status()? != GattCommunicationStatus::Success {
            return Ok(None);
        }
        for svc in svcs.Services()? {
            let chars = svc
                .GetCharacteristicsForUuidWithCacheModeAsync(GattCharacteristicUuids::BatteryLevel()?, BluetoothCacheMode::Cached)?
                .get()?;
            if chars.Status()? != GattCommunicationStatus::Success {
                continue;
            }
            for ch in chars.Characteristics()? {
                let val = ch.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)?.get()?;
                if val.Status()? != GattCommunicationStatus::Success {
                    continue;
                }
                let buf = val.Value()?;
                if buf.Length()? >= 1 {
                    let level = DataReader::FromBuffer(&buf)?.ReadByte()?;
                    let _ = svc.Close();
                    return Ok((level <= 100).then_some(level));
                }
            }
            let _ = svc.Close();
        }
        Ok(None)
    })();
    let _ = dev.Close();
    result
}
