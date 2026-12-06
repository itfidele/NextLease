#!/usr/bin/env bash
# Builds NextLease.app from a release binary, signs it, and writes a .zip and a .dmg.
#
#   scripts/package-macos.sh <binary> <version> <build-number> <label> <out-dir>
#
#   version       Cargo version, e.g. 2.0.1 (CFBundleShortVersionString)
#   build-number  integer build, e.g. the CI run number (CFBundleVersion)
#   label         used in file names, e.g. 2.0.1 or 2.0.1-build.57
#
# Signing: when APPLE_SIGNING_IDENTITY names a "Developer ID Application: …"
# identity in the keychain, the app and disk image are signed with it using the
# hardened runtime (ready for notarization). Otherwise the app is ad-hoc signed.
set -euo pipefail

BIN=$1
VERSION=$2
BUILD=$3
LABEL=$4
OUT=$5

ROOT=$(cd "$(dirname "$0")/.." && pwd)
APP="$OUT/NextLease.app"
STAGE="$OUT/dmg-stage"
IDENTITY=${APPLE_SIGNING_IDENTITY:-}

rm -rf "${APP:?}" "${STAGE:?}"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/NextLease"
chmod 755 "$APP/Contents/MacOS/NextLease"
cp "$ROOT/assets/icons/NextLease.icns" "$APP/Contents/Resources/NextLease.icns"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE.txt"
cp "$ROOT/licenses/THIRD-PARTY.txt" "$APP/Contents/Resources/THIRD-PARTY.txt"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>NextLease</string>
  <key>CFBundleDisplayName</key><string>NextLease</string>
  <key>CFBundleIdentifier</key><string>io.nexttek.nextlease</string>
  <key>CFBundleExecutable</key><string>NextLease</string>
  <key>CFBundleIconFile</key><string>NextLease</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${BUILD}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.business</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Copyright © 2026 Nexttek Solutions LLC</string>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null

if [ -n "$IDENTITY" ]; then
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
else
  codesign --force --sign - "$APP"
fi
codesign --verify --strict "$APP"

ditto -c -k --norsrc --noextattr --noqtn --keepParent "$APP" "$OUT/NextLease-$LABEL-macos-universal.zip"

mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
DMG="$OUT/NextLease-$LABEL-macos-universal.dmg"
hdiutil create -volname "NextLease $LABEL" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "${STAGE:?}"
if [ -n "$IDENTITY" ]; then
  codesign --force --timestamp --sign "$IDENTITY" "$DMG"
fi

echo "Packaged $APP, $(basename "$DMG") and NextLease-$LABEL-macos-universal.zip"
