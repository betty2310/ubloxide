#!/usr/bin/env bash
# Makes the platform icons from docs/design/app-icon.png (1024 px), and the
# Windows icon from docs/design/app-icon-windows*.png.
# Run it on macOS (for iconutil) with ImageMagick installed, after a change
# to the app icon, and commit the results:
#   ubloxide.icns     macOS app bundle
#   ubloxide.ico      Windows exe (crates/ubloxide/build.rs embeds it)
#   ubloxide-512.png  Linux desktop entry
#   title-icon.png    the title bar (crates/ubloxide/assets)
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
source="$here/../../docs/design/app-icon.png"

# Windows shows app icons with no tile behind them, so the .ico has the
# mascot alone, as large as the icon. Up to 48 px, which the taskbar uses,
# it is a simpler drawing with thicker lines and no satellites.
windows="$here/../../docs/design/app-icon-windows.png"
windows_small="$here/../../docs/design/app-icon-windows-small.png"
frames=()
for size in 256 64; do
  frames+=("(" "$windows" -resize "${size}x${size}" ")")
done
for size in 48 40 32 24 20 16; do
  frames+=("(" "$windows_small" -resize "${size}x${size}" ")")
done
magick "${frames[@]}" "$here/ubloxide.ico"

# The title bar shows the small mascot 20 pt high, so make it 60 px high
# for screens up to 3x.
magick "$windows_small" -trim +repage -resize x60 -strip \
  "$here/../../crates/ubloxide/assets/title-icon.png"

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
