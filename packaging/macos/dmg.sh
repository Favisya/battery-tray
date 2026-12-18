#!/bin/sh
# Packs "Battery Tray.app" into a disk image with a link to /Applications (drag to install).
#   packaging/macos/dmg.sh <path to Battery Tray.app> <out.dmg>
# hdiutil ships with macOS, so no extra tools are needed.
set -eu

app=$1
out=$2

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
rm -f "$out"
hdiutil create -volname "Battery Tray" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$out" > /dev/null
echo "$out"
