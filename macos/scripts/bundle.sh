#!/bin/sh
# Builds dist/Sweep.app for Apple silicon and Intel, and wraps it in dist/Sweep.dmg.
set -eu
cd "$(dirname "$0")/.."

app=dist/Sweep.app
iconset=dist/AppIcon.iconset

swift build -c release --arch arm64 --arch x86_64 -Xswiftc -Osize

rm -rf dist
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset" dist/dmg

cp .build/apple/Products/Release/Sweep "$app/Contents/MacOS/"
strip -STx "$app/Contents/MacOS/Sweep"
cp Resources/Info.plist "$app/Contents/"

for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -z $size $size Resources/AppIcon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    sips -z $double $double Resources/AppIcon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"

codesign --force --sign - --options runtime --entitlements Resources/Sweep.entitlements "$app"

cp -R "$app" dist/dmg/
ln -s /Applications dist/dmg/Applications
hdiutil create -quiet -volname Sweep -srcfolder dist/dmg -fs HFS+ -format ULMO dist/Sweep.dmg

rm -r "$iconset" dist/dmg
echo "Built $app and dist/Sweep.dmg"
