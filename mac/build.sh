#!/bin/sh
# Builds iMwassage.app and iMwassage.dmg in build/. Needs macOS and the Command Line Tools, not Xcode.
# SIGN=<identity> signs with your certificate (KEYCHAIN=<file> if it is not in the usual one); without it the app is signed ad hoc.
set -eu
cd "$(dirname "$0")"
rm -rf build && mkdir -p build/AppIcon.iconset
app=build/iMwassage.app/Contents
mkdir -p "$app/MacOS" "$app/Resources"
for arch in arm64 x86_64; do
  swiftc -O -swift-version 5 -target "$arch-apple-macos14.0" -lsqlite3 -o "build/$arch" Sources/*.swift &
done
swift icon.swift build/AppIcon.iconset && iconutil -c icns build/AppIcon.iconset -o "$app/Resources/AppIcon.icns"
wait
lipo -create build/arm64 build/x86_64 -output "$app/MacOS/iMwassage"
cp Info.plist "$app/" && cp -R Resources/* "$app/Resources/"
codesign --force --options runtime --entitlements entitlements.plist ${KEYCHAIN:+--keychain "$KEYCHAIN"} -s "${SIGN:--}" build/iMwassage.app
codesign --verify --strict build/iMwassage.app
mkdir build/dmg && cp -R build/iMwassage.app build/dmg/ && ln -s /Applications build/dmg/Applications
[ ! -f DS_Store ] || cp DS_Store build/dmg/.DS_Store
hdiutil create -quiet -volname iMwassage -srcfolder build/dmg -fs HFS+ -format UDZO build/iMwassage.dmg
echo build/iMwassage.dmg
