#!/usr/bin/env bash
# Builds "Mobile Mirror.app" and a drag-to-install DMG for macOS.
#
# Usage, from the repository root after client/ is built and server/server.jar exists:
#   bash scripts/package_macos.sh <version> <output.dmg>
#
# Used by the release workflow for both the Apple silicon and the Intel DMG.
set -euo pipefail
shopt -s extglob

VER="${1:?usage: package_macos.sh <version> <output.dmg>}"
DMG_OUT="${2:?usage: package_macos.sh <version> <output.dmg>}"
APP="dist/dmg-root/Mobile Mirror.app"

mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources/platform-tools"

cp client/target/release/mobile-mirror-client "$APP/Contents/MacOS/mobile-mirror-client"
chmod +x "$APP/Contents/MacOS/mobile-mirror-client"
cp server/server.jar "$APP/Contents/Resources/server.jar"

if command -v adb >/dev/null 2>&1; then
  cp "$(command -v adb)" "$APP/Contents/Resources/platform-tools/adb"
  chmod +x "$APP/Contents/Resources/platform-tools/adb"
fi

# Bundle SDL3 and FFmpeg built for macOS 11+ (scripts/build_macos_deps.sh).
# Only the major-version file of each: that is the install name they load each other by.
DEPS="${MACOS_DEPS:-dist/macos-deps}"
[ -f "$DEPS/lib/libSDL3.0.dylib" ] || bash scripts/build_macos_deps.sh "$DEPS"
cp -L "$DEPS"/lib/libSDL3.0.dylib "$APP/Contents/Frameworks/"
for name in avcodec avformat avutil swresample; do
  cp -L "$DEPS/lib/lib$name".+([0-9]).dylib "$APP/Contents/Frameworks/"
done

# Fail the build if anything shipped needs a newer macOS than Info.plist promises
for bin in "$APP"/Contents/MacOS/* "$APP"/Contents/Frameworks/*.dylib; do
  minos="$(otool -l "$bin" | awk '$1=="minos"||$1=="version"&&m{print $2; exit} /LC_VERSION_MIN_MACOSX/{m=1}')"
  if [ "${minos%%.*}" -gt 11 ]; then
    echo "ERROR: $bin requires macOS $minos" >&2
    exit 1
  fi
done

# Generate macOS .icns icon from app_icon.png (exact iconutil sizes)
ICONSET="dist/AppIcon.iconset"
mkdir -p "$ICONSET"
for sz in 16 32 128 256 512; do
  sips -z $sz $sz client/assets/app_icon.png --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z $sz2 $sz2 client/assets/app_icon.png --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Mobile Mirror</string>
  <key>CFBundleDisplayName</key>
  <string>Mobile Mirror</string>
  <key>CFBundleIdentifier</key>
  <string>com.mobilemirror.desktop</string>
  <key>CFBundleVersion</key>
  <string>${VER}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VER}</string>
  <key>CFBundleExecutable</key>
  <string>mobile-mirror-client</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSLocalNetworkUsageDescription</key>
  <string>Mobile Mirror advertises an AirPlay receiver on your local network so your iPhone or iPad can mirror wirelessly.</string>
  <key>NSBonjourServices</key>
  <array>
    <string>_airplay._tcp</string>
    <string>_raop._tcp</string>
  </array>
</dict>
</plist>
EOF

# Optional one-click helper. It is unsigned too, so macOS may block it;
# READ ME FIRST.txt (below) has the same steps.
cat > "dist/dmg-root/First Time Open (Bypass Gatekeeper).command" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
if [ -d "/Applications/Mobile Mirror.app" ]; then
  xattr -cr "/Applications/Mobile Mirror.app" || true
  open "/Applications/Mobile Mirror.app"
elif [ -d "$DIR/Mobile Mirror.app" ]; then
  cp -R "$DIR/Mobile Mirror.app" "/Applications/Mobile Mirror.app"
  xattr -cr "/Applications/Mobile Mirror.app" || true
  open "/Applications/Mobile Mirror.app"
fi
EOF
chmod +x "dist/dmg-root/First Time Open (Bypass Gatekeeper).command"

# Plain-text install steps shipped inside every DMG
cat > "dist/dmg-root/READ ME FIRST.txt" <<'EOF'
MOBILE MIRROR - READ ME FIRST (macOS)
=====================================

1. Pick the right download
   - Apple silicon Mac: Apple menu > About This Mac shows "Chip: Apple M..."
     Use MobileMirror-macOS.dmg
   - Intel Mac: About This Mac shows an Intel processor
     Use MobileMirror-macOS-Intel.dmg

2. Install
   Drag "Mobile Mirror" into the Applications folder.

3. Approve the app once
   The app is free and open source, but it is not notarized by Apple, so
   macOS blocks it the first time you open it.
   a. Open "Mobile Mirror" from Applications. When macOS blocks it, click Done.
   b. Open System Settings > Privacy & Security.
   c. Scroll to Security and click "Open Anyway" next to Mobile Mirror.
      If the button is not there yet, try opening the app once more.
   d. Enter your password if asked, then click Open in the next dialog.

4. If macOS says the app is "damaged", or no button appears
   Open Terminal, run the line below, then open Mobile Mirror again:

   xattr -dr com.apple.quarantine "/Applications/Mobile Mirror.app"

5. Allow local network access when macOS asks. It is needed to find
   iPhone and iPad AirPlay devices.

Only approve the app if you trust where you downloaded it from:
https://github.com/Frontend-fuchhey/mobile-mirror/releases
EOF

# Ship the license texts with the app (GPL-3.0-or-later and bundled components)
cp LICENSE "dist/dmg-root/LICENSE.txt"
cp THIRD_PARTY_NOTICES.md "dist/dmg-root/THIRD_PARTY_NOTICES.md"
cp -R LICENSES "dist/dmg-root/LICENSES"

xattr -cr "$APP" || true
codesign --force --deep --sign - "$APP"
ln -s /Applications dist/dmg-root/Applications
hdiutil create -volname "Mobile Mirror" -srcfolder dist/dmg-root -ov -format UDZO "$DMG_OUT"
echo "Built $DMG_OUT"
