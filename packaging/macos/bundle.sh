#!/bin/sh
# Builds "Battery Tray.app" around a compiled binary.
#   packaging/macos/bundle.sh <binary> <version> <out dir>
# The binary also renders the app icon, so it must run on this Mac.
# The icon is rendered by the copy inside the bundle: "$bin" may be a bare name.
set -eu

bin=$1
version=$2
out=$3
here=$(cd "$(dirname "$0")" && pwd)

app="$out/Battery Tray.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/battery-tray"
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"

# App icon: render every size the .icns needs, then pack it.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
iconset="$work/AppIcon.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        px=$((size * scale))
        name="icon_${size}x${size}"
        [ "$scale" = 2 ] && name="${name}@2x"
        "$app/Contents/MacOS/battery-tray" --render "$work/$px.bmp" "$px" 70 app
        sips -s format png "$work/$px.bmp" --out "$iconset/$name.png" > /dev/null
    done
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"

# Ad-hoc signature: required for Apple Silicon after lipo, not a Developer ID.
codesign --force --deep --sign - "$app"
echo "$app"
