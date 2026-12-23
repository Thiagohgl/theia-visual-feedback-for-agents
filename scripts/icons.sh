#!/bin/bash
# Package the same artwork at each native icon resolution.
set -euo pipefail
cd "$(dirname "$0")/.."
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
icons="$temp/Theia.iconset"
mkdir "$icons"
eye=desktop/identity/sight.png
for n in 16 32 128 256 512; do
  sips -Z "$n" "$eye" --out "$icons/icon_${n}x${n}.png" >/dev/null
  sips -Z "$((2*n))" "$eye" --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o Resources/Theia.icns
cp "$icons/icon_256x256@2x.png" docs/theia.png
magick "$eye" -define icon:auto-resize=256,128,64,48,32,16 Resources/Theia.ico
