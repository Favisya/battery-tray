<div align="center">

<img src="docs/tray-menu.svg" alt="Battery Tray: battery levels of wireless devices in the system tray" width="820">

<br>

[![Release](https://img.shields.io/github/v/release/Favisya/battery-tray?style=flat-square&color=34c759)](https://github.com/Favisya/battery-tray/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/Favisya/battery-tray/release.yml?style=flat-square&label=build)](https://github.com/Favisya/battery-tray/actions)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=flat-square&logo=windows)
![macOS](https://img.shields.io/badge/macOS-11%2B-555555?style=flat-square&logo=apple)
![Linux](https://img.shields.io/badge/Linux-KDE%20%7C%20GNOME%20%7C%20XFCE-f0b400?style=flat-square&logo=linux&logoColor=white)
![Rust](https://img.shields.io/badge/made%20with-Rust-dea584?style=flat-square&logo=rust)
[![License: MIT](https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square)](LICENSE)

**A tiny tray app that shows the battery level of your wireless headset, mouse and controller.**<br>
Windows tray, macOS menu bar, Linux panel. One small binary, no background services, no vendor software required.

[**Download**](https://github.com/Favisya/battery-tray/releases/latest) · [Supported devices](#supported-devices) · [Build](#building-from-source) · [Русский](README.ru.md)

</div>

---

## Why

Each brand puts battery info in its own heavy app: Synapse, G HUB, Armoury Crate, iCUE, GG.
Battery Tray reads it straight from the device or from the OS and puts **every device in one tray icon**.

## Features

- 🔋 **iPhone-style tray icon.** A battery that fills up, with the percentage inside. It shows the device that will run out first.
- 🖱️ **All devices at a glance.** Hover the icon for a tooltip, click it for the full list with the data source of each device.
- 🔔 **Low-battery alert.** A system notification when a device drops below 20%, shown once per device until it is charged again.
- ⚡ **Charging state.** The battery turns green while the device is charging.
- 🚀 **Start at login.** One click in the menu turns it on or off (registry on Windows, LaunchAgent on macOS, XDG autostart on Linux).
- 🪶 **Light on resources.** Polls every 5 minutes on a background thread and does nothing in between. Uses about 20 MB of RAM and roughly 0% CPU.
- 📦 **One-file installer on Windows.** Run the exe and click *Yes*: no admin rights, a Start menu entry and an uninstaller in *Settings → Apps*.
- 🌐 **Interface in English and Russian**, picked from the system language.

## Icon states

<p align="center">
  <img src="docs/icon-states.png" alt="Tray icon states: full, good, medium, low (red), charging (green), no data" width="820">
</p>

The fill is white on a dark taskbar and black on a light one. It turns red at 20% and below and green while charging.
On macOS the icon follows Light/Dark mode, on KDE Plasma it follows the color scheme, GNOME's top bar is always dark.

## Install

### Windows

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

### macOS

<p align="center">
  <img src="docs/tray-menu-macos.svg" alt="Battery Tray in the macOS menu bar with its menu open" width="820">
</p>

1. Download **`battery-tray-macos.dmg`** from the [latest release](https://github.com/Favisya/battery-tray/releases/latest) (one build for Apple Silicon and Intel, macOS 11+).
2. Open it and drag **Battery Tray.app** to *Applications*.
3. Start it. The icon shows up in the menu bar, there is no Dock icon. Turn on **Open at login** in its menu.

The same app is also published as `battery-tray-macos.zip`.

> [!NOTE]
> The app is not notarized by Apple, so the first start is blocked. Open *System Settings → Privacy & Security*
> and click **Open Anyway**, or run `xattr -dr com.apple.quarantine "/Applications/Battery Tray.app"` once.

Low-battery alerts come from *Script Editor* in Notification Center (that is how unsigned apps can post them).
Check `"/Applications/Battery Tray.app/Contents/MacOS/battery-tray" --notify-test` if you see none.

### Linux (Ubuntu, Kubuntu, Fedora, Arch, KDE, GNOME, XFCE...)

<p align="center">
  <img src="docs/tray-menu-linux.svg" alt="Battery Tray in the KDE Plasma panel with its menu open" width="820">
</p>

Three builds in the [latest release](https://github.com/Favisya/battery-tray/releases/latest), all x86_64:

| File | For | USB dongles |
|---|---|---|
| `battery-tray_amd64.deb` | Ubuntu, Debian, Mint, Pop!_OS | udev rule included |
| `battery-tray-x86_64.AppImage` | any distro, one file, nothing to install | add the udev rule by hand |
| `battery-tray-linux-x86_64.tar.gz` | any distro, installs to your home folder | `./install.sh --udev` |

**.deb**

```bash
sudo apt install ./battery-tray_amd64.deb
```

Start **Battery Tray** from the app menu and turn on **Open at login** in its menu. Replug USB dongles once after
installing so the udev rule applies to them.

**AppImage**

```bash
chmod +x battery-tray-x86_64.AppImage
./battery-tray-x86_64.AppImage
```

**Open at login** starts this AppImage file, so keep it in a fixed place such as `~/Applications`.
Bluetooth devices work right away; for USB dongles install the rule from the tar.gz archive:
`sudo cp 70-battery-tray.rules /etc/udev/rules.d/ && sudo udevadm control --reload`, then replug the dongle.

**tar.gz**

```bash
tar -xzf battery-tray-linux-x86_64.tar.gz
cd battery-tray-linux-x86_64
./install.sh --udev
```

The script installs to `~/.local/bin`, adds an app menu entry and turns on autostart at login. No root is needed,
except for `--udev`: it asks for `sudo` to install a udev rule that lets your user talk to USB dongles
(Logitech, Razer, ASUS, SteelSeries, Corsair, HyperX). Replug the dongle after that.
Remove everything with `./install.sh --uninstall`.

The icon uses the StatusNotifierItem protocol over D-Bus, so the binary needs no GTK or other system libraries.

| Desktop | Tray icon |
|---|---|
| KDE Plasma 5 / 6, XFCE, Cinnamon, MATE, Budgie, LXQt | works out of the box |
| Ubuntu (GNOME) | works: Ubuntu ships the AppIndicator extension |
| GNOME on Fedora, Arch, Debian... | install the [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/) extension |
| Sway, Hyprland | a bar with a tray, e.g. waybar with the `tray` module |

On KDE the menu opens with a right click, the left click shows the tooltip.

## Supported devices

HID dongles (Razer, Logitech, ASUS, SteelSeries, Corsair, HyperX) are read the same way on all three systems.
Bluetooth comes from the OS, so that part differs per platform.

| Source | How it works | Devices | Status |
|---|---|---|---|
| **Bluetooth (macOS)** | `system_profiler SPBluetoothDataType` and IORegistry `BatteryPercent` | AirPods and Beats (the lower earbud), Magic Mouse / Keyboard / Trackpad, Bluetooth headsets that report battery to macOS | 🧪 |
| **UPower (Linux)** | `org.freedesktop.UPower` over D-Bus, the same data as the KDE/GNOME battery widget | Bluetooth headsets and BLE devices via BlueZ, Logitech via the kernel `hid-logitech-hidpp` driver, PlayStation / Nintendo / Xbox (xpadneo) controllers | 🧪 |
| **Bluetooth (Windows)** | PnP property `DEVPKEY_Bluetooth_Battery` `{104EA319-…} 2` | Classic BT headsets and earbuds with HFP (AirPods, Sony, JBL, Bose…), BLE devices that Windows itself reads | ✅ tested (Xbox Wireless Controller) |
| **Bluetooth LE** | GATT Battery Service `0x180F` / Battery Level `0x2A19` via WinRT | Any connected BLE mouse, keyboard or headset with the standard battery service | ✅ |
| **Razer** | Synapse 90-byte feature reports, class `0x07`: `0x80` level, `0x84` charging | Razer wireless mice, keyboards and headsets with a dongle (VID `1532`) | ✅ tested (Viper V3 Pro) |
| **Logitech** | HID++ 2.0 features `0x1004` Unified Battery, `0x1000` Battery Status, `0x1001` Battery Voltage | Unifying, Lightspeed and Bolt receivers (up to 6 devices each), direct HID++ devices | 🧪 not tested on hardware |
| **ASUS ROG** | Vendor report `0xCC`: `CC 12 09` level, `CC 12 08` charging | ROG Delta II (2.4 GHz dongle `0B05:1AFA`) | ✅ tested |
| **SteelSeries** | `06 18` (Arctis 7 / Pro), `00 B0` (Arctis Nova 7 family) | Arctis 7 2017/2019, Arctis Pro, Arctis Nova 7 / 7X / 7 Gen 2 | 🧪 not tested on hardware |
| **Corsair** | `C9 64` | VOID Wireless, VOID PRO, VOID RGB Elite Wireless | 🧪 not tested on hardware |
| **HyperX** | Per-model protocols | Cloud Flight, Cloud Alpha Wireless, Cloud II Wireless, Cloud Alpha 2 Wireless | 🧪 not tested on hardware |

🧪 means the protocol comes from open-source projects ([HeadsetControl](https://github.com/Sapd/HeadsetControl), [openrazer](https://github.com/openrazer/openrazer), [Solaar](https://github.com/pwr-Solaar/Solaar)) and has not been checked on a real device yet.
If you own one of these devices, a report (works / does not work, plus the output of `battery-tray --dump out.txt`) is very welcome. Please open an issue.

> [!TIP]
> A sleeping mouse or a headset that is turned off disappears from the list until it wakes up, because the dongle cannot read its battery.

> [!TIP]
> Linux: if a Bluetooth headset shows no battery, enable `Experimental = true` in the `[General]` section of
> `/etc/bluetooth/main.conf` and restart Bluetooth. Older BlueZ versions only pass headset battery levels with it.

## Building from source

Requirements: [Rust](https://rustup.rs) 1.89 or newer, plus:

- **Windows:** the MSVC toolchain and *Visual Studio Build Tools* with the **Desktop development with C++** workload;
- **macOS:** Xcode Command Line Tools (`xcode-select --install`);
- **Linux:** nothing else. All dependencies are pure Rust, no `-dev` packages needed.

```bash
git clone https://github.com/Favisya/battery-tray
cd battery-tray
cargo build --release
# -> target/release/battery-tray (battery-tray.exe on Windows)
```

Packages:

- macOS: `packaging/macos/bundle.sh target/release/battery-tray 0.2.0 dist` wraps the binary into `Battery Tray.app`,
  then `packaging/macos/dmg.sh "dist/Battery Tray.app" dist/battery-tray-macos.dmg` packs the disk image.
- Linux .deb: `cargo install cargo-deb`, then `cargo deb`.
- Linux AppImage: `packaging/linux/appimage.sh` (see the workflow for the pinned appimagetool and runtime).

Every push is built by GitHub Actions on Windows, macOS and Linux. Pushing a `v*` tag publishes a release with the exe,
the macOS .dmg and .zip, the Linux .deb, AppImage and tar.gz automatically.

### Command line

| Flag | What it does |
|---|---|
| `--install [--quiet]` | Windows: install (or update) for the current user |
| `--uninstall [--quiet]` | Windows: remove the app, the shortcut, autostart and the Apps entry |
| `--autostart on\|off` | Same switch as in the tray menu |
| `--dump [file]` | Poll all devices once, print the result or write it to a file |
| `--notify-test` | macOS / Linux: show a sample low-battery notification |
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
├── main.rs              command-line tools, then the platform tray
├── tray.rs              shared: polling thread, shown device, texts, low-battery alerts
├── theme.rs             light or dark taskbar / menu bar / panel
├── icon/                iPhone-style battery icon renderer
│   ├── gdi.rs           Windows: number via GDI, HICON
│   └── font.rs          macOS / Linux: number via a system font
├── platform/
│   ├── windows/         Win32 tray, installer, registry autostart
│   └── unix/            macOS / Linux tray (tray-icon), notifications, autostart
└── sources/
    ├── hid/             Razer, Logitech, ASUS, SteelSeries, Corsair, HyperX (all platforms)
    ├── windows/         PnP Bluetooth battery property, BLE GATT
    ├── macos.rs         system_profiler + IORegistry
    └── linux.rs         UPower over D-Bus
packaging/
├── macos/               Info.plist, the .app bundle and .dmg scripts
├── linux/               install.sh, AppImage script, .desktop file, icon, udev rule for dongles
└── debian/              .deb maintainer scripts (reload udev rules)
```

## License

[MIT](LICENSE)
