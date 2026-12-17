#!/usr/bin/env bash
set -euo pipefail

# Build Wolf Basic Studio.app bundle and compressed .dmg disk image on macOS.
# Usage: build-dmg.sh <rust-target> <platform> <version> <out-dir>

TARGET="${1:?rust target (e.g. aarch64-apple-darwin)}"
PLATFORM="${2:?platform (e.g. macos-aarch64)}"
VERSION="${3:?version (e.g. 0.4.0)}"
OUT_DIR="${4:?output directory}"

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
REL_DIR="$ROOT_DIR/target/$TARGET/release"

mkdir -p "$OUT_DIR"
OUT_ABS="$(cd -- "$OUT_DIR" && pwd)"

for bin in wb-ide wb wb-stub; do
    if [[ ! -x "$REL_DIR/$bin" ]]; then
        echo "Missing release binary: $REL_DIR/$bin" >&2
        exit 1
    fi
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Generate .icns icon from assets/wolfbasic.png
ICONSET="$WORK/wolfbasic.iconset"
mkdir -p "$ICONSET"
SRC_PNG="$ROOT_DIR/assets/wolfbasic.png"
for px in 16 32 128 256; do
    sips -z "$px" "$px" "$SRC_PNG" --out "$ICONSET/icon_${px}x${px}.png" >/dev/null
    px2=$((px * 2))
    sips -z "$px2" "$px2" "$SRC_PNG" --out "$ICONSET/icon_${px}x${px}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$WORK/wolfbasic.icns"

# Assemble Wolf Basic Studio.app bundle
DMG_STAGE="$WORK/dmg"
APP="$DMG_STAGE/Wolf Basic Studio.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$REL_DIR/wb-ide" "$APP/Contents/MacOS/wb-ide"
cp "$REL_DIR/wb" "$APP/Contents/MacOS/wb"
cp "$REL_DIR/wb-stub" "$APP/Contents/MacOS/wb-stub"
cp "$ROOT_DIR/wolfbasic" "$APP/Contents/MacOS/wolfbasic"
chmod +x "$APP/Contents/MacOS/"*

cp "$WORK/wolfbasic.icns" "$APP/Contents/Resources/wolfbasic.icns"
cp -R "$ROOT_DIR/examples" "$APP/Contents/Resources/examples"
cp "$ROOT_DIR/README.md" "$ROOT_DIR/COPYRIGHT" "$ROOT_DIR/LICENSE" "$ROOT_DIR/LICENSE-MIT" "$ROOT_DIR/LICENSE-APACHE" "$APP/Contents/Resources/"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Wolf Basic Studio</string>
  <key>CFBundleDisplayName</key>
  <string>Wolf Basic Studio</string>
  <key>CFBundleIdentifier</key>
  <string>com.intelligentwolf.wolfbasic</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleExecutable</key>
  <string>wb-ide</string>
  <key>CFBundleIconFile</key>
  <string>wolfbasic</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSHumanReadableCopyright</key>
  <string>Copyright (c) 2026 IntelligentWolf Ltd, Oak House, Reeds Crescent, Watford WD24 4QP</string>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key>
      <string>Wolf Basic Project</string>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>vbp</string>
      </array>
      <key>CFBundleTypeRole</key>
      <string>Editor</string>
    </dict>
  </array>
</dict>
</plist>
EOF

# Ad-hoc sign the app bundle cleanly
codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

ln -s /Applications "$DMG_STAGE/Applications"

cat > "$DMG_STAGE/README-macOS.txt" <<'EOF'
Wolf Basic Studio for macOS
===========================

1. Drag "Wolf Basic Studio.app" onto the "Applications" shortcut.
2. Since this release uses ad-hoc code signing rather than Apple notarization,
   if macOS blocks the first launch, clear the quarantine attribute in Terminal:

     xattr -dr com.apple.quarantine "/Applications/Wolf Basic Studio.app"

3. Optional: expose the CLI ("wolfbasic" and "wb") in Terminal:

     sudo ln -sf "/Applications/Wolf Basic Studio.app/Contents/MacOS/wolfbasic" /usr/local/bin/wolfbasic
     sudo ln -sf "/Applications/Wolf Basic Studio.app/Contents/MacOS/wb" /usr/local/bin/wb

Website: https://wolfbasic.com/
Copyright (c) 2026 IntelligentWolf Ltd, Oak House, Reeds Crescent, Watford WD24 4QP
EOF

DMG_OUT="$OUT_ABS/WolfBasic-${VERSION}-${PLATFORM}.dmg"
hdiutil create -volname "Wolf Basic ${VERSION}" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_OUT"
echo "Built macOS DMG: $DMG_OUT"
