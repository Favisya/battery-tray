#!/bin/sh
# Builds battery-tray-x86_64.AppImage around a compiled binary.
#   packaging/linux/appimage.sh <binary> <appimagetool> <runtime> <out.AppImage>
# appimagetool and the type2 runtime are downloaded (and checked) by CI; the runtime is
# passed explicitly so appimagetool does not fetch an unpinned one.
# The binary only needs glibc: the tray talks D-Bus in pure Rust, so no libraries are bundled.
set -eu

bin=$1
tool=$2
runtime=$3
out=$4
here=$(cd "$(dirname "$0")" && pwd)

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
app="$dir/AppDir"
icons="$app/usr/share/icons/hicolor/256x256/apps"
mkdir -p "$app/usr/bin" "$app/usr/share/applications" "$icons"
install -m 755 "$bin" "$app/usr/bin/battery-tray"
install -m 644 "$here/battery-tray.desktop" "$app/usr/share/applications/battery-tray.desktop"
install -m 644 "$here/battery-tray.png" "$icons/battery-tray.png"
cp "$here/battery-tray.desktop" "$here/battery-tray.png" "$app/"
ln -s usr/bin/battery-tray "$app/AppRun"

# CI runners have no FUSE: let appimagetool (itself an AppImage) unpack itself.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$tool" --runtime-file "$runtime" "$app" "$out"
