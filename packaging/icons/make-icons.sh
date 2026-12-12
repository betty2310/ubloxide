#!/usr/bin/env bash
# Makes the platform icons from docs/design/app-icon*.png (pixel art on a
# 64x64 grid, with dedicated 32x32 and 16x16 small sprites) and the Windows
# icon from docs/design/app-icon-windows*.png.
# Run it on macOS (for iconutil) with ImageMagick installed, after a change
# to the app icon, and commit the results:
#   ubloxide.icns     macOS app bundle
#   ubloxide.ico      Windows exe (crates/ubloxide/build.rs embeds it)
#   ubloxide-512.png  Linux desktop entry
#   title-icon.png    the title bar (crates/ubloxide/assets)
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
design="$here/../../docs/design"
source="$design/app-icon.png"
source_32="$design/app-icon-small.png"
source_16="$design/app-icon-16.png"

# Windows shows app icons with no tile behind them, so the .ico has the
# mascot alone. Power-of-2 sizes use nearest-neighbor (-filter point) to
# keep the pixel grid razor crisp; non-power-of-2 sizes (48, 40, 24, 20)
# use sharp Catrom downscaling from the 1024 px 32x32 source.
windows="$design/app-icon-windows.png"
windows_small="$design/app-icon-windows-small.png"
windows_16="$design/app-icon-windows-16.png"

frames=(
  "(" "$windows" -filter point -resize 256x256 ")"
  "(" "$windows" -filter point -resize 64x64 ")"
  "(" "$windows_small" -filter Catrom -resize 48x48 ")"
  "(" "$windows_small" -filter Catrom -resize 40x40 ")"
  "(" "$windows_small" -filter point -resize 32x32 ")"
  "(" "$windows_small" -filter Catrom -resize 24x24 ")"
  "(" "$windows_small" -filter Catrom -resize 20x20 ")"
  "(" "$windows_16" ")"
)
magick "${frames[@]}" "$here/ubloxide.ico"

# The title bar shows the small mascot 20 pt high (26x20 pt box), so trim
# the 32x32 sprite (26x20 art pixels) and scale nearest-neighbor to 78x60
# for crisp 1x/2x/3x rendering.
magick "$windows_small" -trim +repage -filter point -resize x60 -strip \
  "PNG32:$here/../../crates/ubloxide/assets/title-icon.png"

# Linux desktop entry: exact 8x nearest-neighbor of the 64x64 pixel icon.
magick "$source" -filter point -resize 512x512 -strip "PNG32:$here/ubloxide-512.png"

# macOS .icns: exact nearest-neighbor for 64..1024, dedicated sprites for 32 and 16.
# Use PNG32: so iconutil always gets 8-bit RGBA (it rejects indexed-palette PNGs).
tmpdir="$(mktemp -d /tmp/ubloxide-iconset.XXXXXX)"
iconset="$tmpdir/ubloxide.iconset"
mkdir -p "$iconset"
magick "$source_16" -strip "PNG32:$iconset/icon_16x16.png"
magick "$source_32" -strip "PNG32:$iconset/icon_16x16@2x.png"
magick "$source_32" -strip "PNG32:$iconset/icon_32x32.png"
magick "$source" -filter point -resize 64x64 -strip "PNG32:$iconset/icon_32x32@2x.png"
magick "$source" -filter point -resize 128x128 -strip "PNG32:$iconset/icon_128x128.png"
magick "$source" -filter point -resize 256x256 -strip "PNG32:$iconset/icon_128x128@2x.png"
magick "$source" -filter point -resize 256x256 -strip "PNG32:$iconset/icon_256x256.png"
magick "$source" -filter point -resize 512x512 -strip "PNG32:$iconset/icon_256x256@2x.png"
magick "$source" -filter point -resize 512x512 -strip "PNG32:$iconset/icon_512x512.png"
magick "$source" -strip "PNG32:$iconset/icon_512x512@2x.png"

iconutil --convert icns --output "$here/ubloxide.icns" "$iconset"
rm -rf "$tmpdir"
