#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "ERROR: scripts/package-macos.sh must be executed on macOS." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
ARCH="$(uname -m)"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$ROOT_DIR/target/macos-bundle"
APP_BUNDLE="$STAGE_DIR/VidKatalog.app"
OUT_DMG="$DIST_DIR/VidKatalog-${VERSION}-macos-${ARCH}.dmg"

echo "==> Building VidKatalog v${VERSION} for macOS (${ARCH})..."
cargo build --release --locked -p yt-gui

rm -rf "$STAGE_DIR"
mkdir -p \
  "$APP_BUNDLE/Contents/MacOS" \
  "$APP_BUNDLE/Contents/Resources" \
  "$DIST_DIR"

cp "$ROOT_DIR/target/release/yt-gui" "$APP_BUNDLE/Contents/MacOS/yt-gui"
chmod +x "$APP_BUNDLE/Contents/MacOS/yt-gui"
cp "$ROOT_DIR/assets/vidkatalog.svg" "$APP_BUNDLE/Contents/Resources/vidkatalog.svg"
cp "$ROOT_DIR/assets/vidkatalog.png" "$APP_BUNDLE/Contents/Resources/vidkatalog.png"
if [[ -d "$ROOT_DIR/locales" ]]; then
  mkdir -p "$APP_BUNDLE/Contents/Resources/locales"
  cp "$ROOT_DIR"/locales/*.json "$APP_BUNDLE/Contents/Resources/locales/"
fi

cat > "$APP_BUNDLE/Contents/MacOS/VidKatalog" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export PATH="/opt/homebrew/bin:/usr/local/bin:${HOME}/.local/bin:${PATH}"
if [[ -d "/opt/homebrew/lib/gstreamer-1.0" ]]; then
  export GST_PLUGIN_PATH="/opt/homebrew/lib/gstreamer-1.0:${GST_PLUGIN_PATH:-}"
elif [[ -d "/usr/local/lib/gstreamer-1.0" ]]; then
  export GST_PLUGIN_PATH="/usr/local/lib/gstreamer-1.0:${GST_PLUGIN_PATH:-}"
fi
exec "${HERE}/yt-gui" "$@"
EOF
chmod +x "$APP_BUNDLE/Contents/MacOS/VidKatalog"

cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>VidKatalog</string>
  <key>CFBundleDisplayName</key>
  <string>VidKatalog</string>
  <key>CFBundleIdentifier</key>
  <string>com.alexkley.vidkatalog</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>VidKatalog</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

ln -sf /Applications "$STAGE_DIR/Applications"
rm -f "$OUT_DMG"
hdiutil create \
  -volname "VidKatalog ${VERSION}" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  "$OUT_DMG"

echo "==> Done! macOS DMG created at: $OUT_DMG"
ls -lh "$OUT_DMG"

