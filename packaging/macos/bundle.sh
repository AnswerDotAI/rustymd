#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    echo "Usage: $0 <binary> <out-app>" >&2
    exit 1
fi

bin="$1"
out_app="$2"
[ -f "$bin" ] || { echo "Binary not found: $bin" >&2; exit 1; }

root=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
plist_tmpl="$root/packaging/macos/Info.plist"
icon_png="$root/assets/rustymd.png"

version=$(awk '
    /^\[package\]/ { in_pkg = 1; next }
    /^\[/          { in_pkg = 0 }
    in_pkg && /^version[[:space:]]*=/ {
        sub(/^[^"]*"/, ""); sub(/".*$/, ""); print; exit
    }
' "$root/Cargo.toml")
[ -n "$version" ] || { echo "Could not read [package].version from $root/Cargo.toml" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

app="$tmp/RustyMD.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

cp "$bin" "$app/Contents/MacOS/rustymd"
chmod 755 "$app/Contents/MacOS/rustymd"
sed "s/@VERSION@/$version/g" "$plist_tmpl" > "$app/Contents/Info.plist"

iconset="$tmp/rustymd.iconset"
mkdir -p "$iconset"
for spec in \
    "16:icon_16x16.png" \
    "32:icon_16x16@2x.png" \
    "32:icon_32x32.png" \
    "64:icon_32x32@2x.png" \
    "128:icon_128x128.png" \
    "256:icon_128x128@2x.png" \
    "256:icon_256x256.png" \
    "512:icon_256x256@2x.png" \
    "512:icon_512x512.png" \
    "1024:icon_512x512@2x.png"
do
    px="${spec%%:*}"
    name="${spec#*:}"
    sips -z "$px" "$px" "$icon_png" --out "$iconset/$name" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/rustymd.icns"

codesign --force --deep -s - "$app"

mkdir -p "$(dirname "$out_app")"
rm -rf "$out_app"
mv "$app" "$out_app"
