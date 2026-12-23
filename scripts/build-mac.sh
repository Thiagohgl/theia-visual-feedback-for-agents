#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
old="$HOME/Applications/Theia.app"
id=local.theia.desktop
if [[ -d "$old" ]]; then
  id=$(plutil -extract CFBundleIdentifier raw "$old/Contents/Info.plist")
  case "$id" in local.theia.desktop|local.thiago.redline.desktop) ;; *) echo "Unexpected bundle identifier $id" >&2; exit 1 ;; esac
fi
mkdir -p dist
folder=$(mktemp -d dist/build.XXXXXX)
trap 'rm -rf "$folder"' EXIT
app="$folder/Theia.app"
mkdir -p "$app/Contents/"{MacOS,Resources}
cp target/release/theia "$app/Contents/MacOS/Theia"
cp Resources/Theia.icns speech/NOTICE.md desktop/identity/fonts/*txt "$app/Contents/Resources/"
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Theia</string>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleExecutable</key><string>Theia</string>
<key>CFBundleIconFile</key><string>Theia.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>3</string>
<key>CFBundleShortVersionString</key><string>3.0.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSMicrophoneUsageDescription</key><string>Theia transcribes your feedback on this computer.</string>
<key>NSScreenCaptureUsageDescription</key><string>Theia takes a screenshot for each feedback point.</string>
</dict></plist>
PLIST
support="$HOME/Library/Application Support"
key="$support/Theia/Signing/Theia.p12"
legacy="$support/Redline/Signing/Redline.p12"
if [[ "$id" == local.thiago.redline.desktop && -e "$legacy" ]]; then key="$legacy"; fi
codesign --force -s "${THEIA_SIGNING_IDENTITY:--}" "$app"
if [[ -z "${THEIA_SIGNING_IDENTITY:-}" ]];then bash sign-local.sh "$folder" "$key"; fi
codesign --verify --deep --strict "$app"
if [[ -d "$old" ]];then
  req=$(codesign -d -r- "$old" 2>/dev/null | sed -E 's/^#? *designated => //')
  codesign --verify --strict "-R=$req" "$app"
fi
if [[ -e dist/Theia.app ]];then mv dist/Theia.app "$folder/previous.app";fi
mv "$app" dist/Theia.app
echo "Built dist/Theia.app"
