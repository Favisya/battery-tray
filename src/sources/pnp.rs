//! Battery level that Windows itself publishes for Bluetooth devices
//! (classic BT headsets via HFP, many BLE devices): PnP property
//! `{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2` (DEVPKEY_Bluetooth_Battery).

use crate::model::Reading;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_FriendlyName, DEVPROPTYPE};
use windows::Win32::Foundation::DEVPROPKEY;

const BATTERY_KEY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

pub fn poll() -> Vec<Reading> {
    let mut out = Vec::new();
    for id in present_device_ids() {
        let upper = id.to_uppercase();
        if !upper.starts_with("BTH") {
            continue; // property only exists on Bluetooth nodes; skip the rest cheaply
        }
        let Some(inst) = locate(&id) else { continue };
        let Some(level) = battery(inst) else { continue };
        // Profile/service child nodes ("BTHENUM\{uuid}...", "BTHLEDEVICE\...") have generic
        // names like "Hands-Free AG"; the parent device node carries the real device name.
        let name_node = if upper.starts_with("BTHENUM\\{") || upper.starts_with("BTHLEDEVICE\\") {
            parent(inst).unwrap_or(inst)
        } else {
            inst
        };
        let name = friendly_name(name_node)
            .or_else(|| friendly_name(inst))
            .unwrap_or_else(|| "Bluetooth device".into());
        out.push(Reading::new(name, level, None, "Bluetooth (Windows)"));
    }
    out
}

fn present_device_ids() -> Vec<String> {
    unsafe {
        let mut len = 0u32;
        if CM_Get_Device_ID_List_SizeW(&mut len, PCWSTR::null(), CM_GETIDLIST_FILTER_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        let mut buf = vec![0u16; len as usize + 1];
        if CM_Get_Device_ID_ListW(PCWSTR::null(), &mut buf, CM_GETIDLIST_FILTER_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        buf.split(|&c| c == 0)
            .filter(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}

fn locate(id: &str) -> Option<u32> {
    let w: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    let mut inst = 0u32;
    unsafe {
        (CM_Locate_DevNodeW(&mut inst, PCWSTR(w.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some(inst)
    }
}

fn parent(inst: u32) -> Option<u32> {
    let mut p = 0u32;
    unsafe { (CM_Get_Parent(&mut p, inst, 0) == CR_SUCCESS).then_some(p) }
}

fn prop(inst: u32, key: &DEVPROPKEY, buf: &mut [u8]) -> Option<usize> {
    let mut ty = DEVPROPTYPE(0);
    let mut size = buf.len() as u32;
    let r = unsafe { CM_Get_DevNode_PropertyW(inst, key, &mut ty, Some(buf.as_mut_ptr()), &mut size, 0) };
    (r == CR_SUCCESS).then_some(size as usize)
}

fn battery(inst: u32) -> Option<u8> {
    let mut b = [0u8; 4];
    let n = prop(inst, &BATTERY_KEY, &mut b)?;
    (n >= 1 && b[0] <= 100).then_some(b[0])
}

fn friendly_name(inst: u32) -> Option<String> {
    let mut b = [0u8; 512];
    let n = prop(inst, &DEVPKEY_Device_FriendlyName, &mut b)?;
    let w: Vec<u16> = b[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let s = String::from_utf16_lossy(&w);
    (!s.trim().is_empty()).then_some(s)
}
