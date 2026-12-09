<div align="center">

<img src="docs/tray-menu.svg" alt="Battery Tray: battery levels of wireless devices in the Windows 11 tray" width="820">

<br>

[![Release](https://img.shields.io/github/v/release/Favisya/battery-tray?style=flat-square&color=34c759)](https://github.com/Favisya/battery-tray/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/Favisya/battery-tray/release.yml?style=flat-square&label=build)](https://github.com/Favisya/battery-tray/actions)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=flat-square&logo=windows)
![Rust](https://img.shields.io/badge/made%20with-Rust-dea584?style=flat-square&logo=rust)
[![License: MIT](https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square)](LICENSE)

**A tiny tray app that shows the battery level of your wireless headset, mouse and controller.**<br>
One ~0.8 MB `.exe`, no background services, no vendor software required.

[**Download**](https://github.com/Favisya/battery-tray/releases/latest) · [Supported devices](#supported-devices) · [Build](#building-from-source) · [Русский](README.ru.md)

</div>

---

## Why

Each brand puts battery info in its own heavy app: Synapse, G HUB, Armoury Crate, iCUE, GG.
Battery Tray reads it straight from the device or from Windows and puts **every device in one tray icon**.

## Features

- 🔋 **iPhone-style tray icon.** A battery that fills up, with the percentage inside. It shows the device that will run out first.
- 🖱️ **All devices at a glance.** Hover the icon for a tooltip, click it for the full list with the data source of each device.
- 🔔 **Low-battery alert.** A Windows notification when a device drops below 20%, shown once per device until it is charged again.
- ⚡ **Charging state.** The battery turns green while the device is charging.
- 🚀 **Start with Windows.** One click in the menu turns it on or off.
- 🪶 **Light on resources.** Polls every 5 minutes on a background thread and does nothing in between. Uses about 20 MB of RAM and roughly 0% CPU.
- 📦 **One-file installer.** Run the exe and click *Yes*: no admin rights, a Start menu entry and an uninstaller in *Settings → Apps*.
- 🌐 **Interface in English and Russian**, picked from the Windows display language.

## Icon states

<p align="center">
  <img src="docs/icon-states.png" alt="Tray icon states: full, good, medium, low (red), charging (green), no data" width="820">
</p>

The fill is white on a dark taskbar and black on a light one. It turns red at 20% and below and green while charging.

## Install

1. Download **`battery-tray.exe`** from the [latest release](https://github.com/Favisya/battery-tray/releases/latest).
2. Run it and click **Yes** in *“Install Battery Tray?”*.

The installer:

- copies the app to `%LOCALAPPDATA%\Programs\BatteryTray` (no admin rights needed);
- adds a Start menu shortcut;
- turns on *Start with Windows*;
- pins the icon to the taskbar instead of hiding it under **^**;
- registers an uninstaller in **Settings → Apps → Battery Tray**.

To **update**, run a newer exe the same way. The running copy is closed and replaced.
Click **No** to run the exe as a portable app without installing it.

> [!NOTE]
> The exe is not code-signed, so Windows SmartScreen may show *“Windows protected your PC”*.
> Click **More info → Run anyway**.

## Supported devices

| Source | How it works | Devices | Status |
|---|---|---|---|
| **Bluetooth (Windows)** | PnP property `DEVPKEY_Bluetooth_Battery` `{104EA319-…} 2` | Classic BT headsets and earbuds with HFP (AirPods, Sony, JBL, Bose…), BLE devices that Windows itself reads | ✅ tested (Xbox Wireless Controller) |
| **Bluetooth LE** | GATT Battery Service `0x180F` / Battery Level `0x2A19` via WinRT | Any connected BLE mouse, keyboard or headset with the standard battery service | ✅ |
| **Razer** | Synapse 90-byte feature reports, class `0x07`: `0x80` level, `0x84` charging | Razer wireless mice, keyboards and headsets with a dongle (VID `1532`) | ✅ tested (Viper V3 Pro) |
| **Logitech** | HID++ 2.0 features `0x1004` Unified Battery, `0x1000` Battery Status, `0x1001` Battery Voltage | Unifying, Lightspeed and Bolt receivers (up to 6 devices each), direct HID++ devices | 🧪 not tested on hardware |
| **ASUS ROG** | Vendor report `0xCC`: `CC 12 09` level, `CC 12 08` charging | ROG Delta II (2.4 GHz dongle `0B05:1AFA`) | ✅ tested |
| **SteelSeries** | `06 18` (Arctis 7 / Pro), `00 B0` (Arctis Nova 7 family) | Arctis 7 2017/2019, Arctis Pro, Arctis Nova 7 / 7X / 7 Gen 2 | 🧪 not tested on hardware |
| **Corsair** | `C9 64` | VOID Wireless, VOID PRO, VOID RGB Elite Wireless | 🧪 not tested on hardware |
| **HyperX** | Per-model protocols | Cloud Flight, Cloud Alpha Wireless, Cloud II Wireless, Cloud Alpha 2 Wireless | 🧪 not tested on hardware |

🧪 means the protocol comes from open-source projects ([HeadsetControl](https://github.com/Sapd/HeadsetControl), [openrazer](https://github.com/openrazer/openrazer), [Solaar](https://github.com/pwr-Solaar/Solaar)) and has not been checked on a real device yet.
If you own one of these devices, a report (works / does not work, plus the output of `battery-tray.exe --dump out.txt`) is very welcome. Please open an issue.

> [!TIP]
> A sleeping mouse or a headset that is turned off disappears from the list until it wakes up, because the dongle cannot read its battery.

## Building from source

Requirements: [Rust](https://rustup.rs) (MSVC toolchain) and *Visual Studio Build Tools* with the **Desktop development with C++** workload.

```powershell
git clone https://github.com/Favisya/battery-tray
cd battery-tray
cargo build --release
# -> target\release\battery-tray.exe
```

Every push is built by GitHub Actions. Pushing a `v*` tag publishes a release with the exe automatically.

### Command line

| Flag | What it does |
|---|---|
| `--install [--quiet]` | Install (or update) for the current user |
| `--uninstall [--quiet]` | Remove the app, the shortcut, autostart and the Apps entry |
| `--autostart on\|off` | Same switch as in the tray menu |
| `--dump <file>` | Poll all devices once and write the result to a file |
| `--preview <file.bmp>` | Render the tray icon at several sizes and levels |

## Adding a device

HID drivers live in [`src/sources/hid/`](src/sources/hid). A driver implements one trait:

```rust
pub trait Driver: Send {
    /// Cheap check by USB ids.
    fn supports(&self, vid: u16, pid: u16) -> bool;
    /// All HID collections of one VID:PID → zero or more readings.
    fn read(&mut self, api: &HidApi, ifaces: &[&DeviceInfo]) -> Vec<Reading>;
}
```

Add your driver to `drivers()` in [`src/sources/hid/mod.rs`](src/sources/hid/mod.rs) and you are done.
The dev tool `cargo run --example hidprobe -- list <vid>` lists the HID collections and report descriptors of a device and can send raw reports to it, which helps when reverse-engineering a new protocol.

```
src/
├── main.rs          tray icon, menu, notifications, polling thread
├── icon.rs          iPhone-style battery icon renderer
├── install.rs       one-file per-user installer / uninstaller
├── autostart.rs     HKCU\…\Run
└── sources/
    ├── pnp.rs       Windows Bluetooth battery property
    ├── gatt.rs      BLE GATT Battery Service
    └── hid/         Razer, Logitech, ASUS, SteelSeries, Corsair, HyperX
```

## License

[MIT](LICENSE)
