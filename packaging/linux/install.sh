#!/bin/sh
# Installs Battery Tray for the current user (no root):
#   ~/.local/bin/battery-tray, an app menu entry, autostart at login.
# The udev rule for USB dongles needs root and is only installed with --udev (asks for sudo).
#   ./install.sh [--udev]
#   ./install.sh --uninstall
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bin_dir="$HOME/.local/bin"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
apps_dir="$data_dir/applications"
icon_dir="$data_dir/icons/hicolor/256x256/apps"
rules=/etc/udev/rules.d/70-battery-tray.rules

if [ "${1:-}" = "--uninstall" ]; then
    pkill -x battery-tray 2>/dev/null || true
    "$bin_dir/battery-tray" --autostart off 2>/dev/null || true
    rm -f "$bin_dir/battery-tray" "$apps_dir/battery-tray.desktop" "$icon_dir/battery-tray.png"
    if [ -f "$rules" ]; then
        echo "Removing $rules (sudo)"
        sudo rm -f "$rules" && sudo udevadm control --reload
    fi
    echo "Battery Tray removed."
    exit 0
fi

mkdir -p "$bin_dir" "$apps_dir" "$icon_dir"
pkill -x battery-tray 2>/dev/null || true
install -m 755 "$here/battery-tray" "$bin_dir/battery-tray"
install -m 644 "$here/battery-tray.png" "$icon_dir/battery-tray.png"
sed "s|^Exec=.*|Exec=$bin_dir/battery-tray|" "$here/battery-tray.desktop" > "$apps_dir/battery-tray.desktop"
"$bin_dir/battery-tray" --autostart on

if [ "${1:-}" = "--udev" ]; then
    echo "Installing $rules (sudo)"
    sudo install -m 644 "$here/70-battery-tray.rules" "$rules"
    sudo udevadm control --reload
    sudo udevadm trigger --subsystem-match=hidraw
fi

nohup "$bin_dir/battery-tray" > /dev/null 2>&1 &
echo "Battery Tray installed and started. It also starts at login."
