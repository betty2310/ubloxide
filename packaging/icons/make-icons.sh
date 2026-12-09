#!/usr/bin/env bash
# Makes the platform icons from docs/design/app-icon.png (1024 px).
# Run it on macOS (for iconutil) with ImageMagick installed, after a change
# to the app icon, and commit the results:
#   ubloxide.icns     macOS app bundle
#   ubloxide.ico      Windows exe (crates/ubloxide/build.rs embeds it)
#   ubloxide-512.png  Linux desktop entry
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
source="$here/../../docs/design/app-icon.png"

magick "$source" -define icon:auto-resize=256,128,64,48,32,24,16 "$here/ubloxide.ico"
magick "$source" -resize 512x512 "$here/ubloxide-512.png"

iconset="$(mktemp -d)/ubloxide.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$source" --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$source" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil --convert icns --output "$here/ubloxide.icns" "$iconset"
rm -rf "$(dirname "$iconset")"
