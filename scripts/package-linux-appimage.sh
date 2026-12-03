#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
ARCH="${ARCH:-x86_64}"
DIST_DIR="$ROOT_DIR/dist"
BUILD_DIR="$ROOT_DIR/target/appimage"
APPDIR="$BUILD_DIR/VidKatalog.AppDir"
OUT_APPIMAGE="$DIST_DIR/VidKatalog-${VERSION}-${ARCH}.AppImage"

echo "==> Packaging VidKatalog v${VERSION} (${ARCH} AppImage)"

if [[ "${SKIP_CARGO_BUILD:-0}" != "1" ]]; then
  echo "==> Building release binary (yt-gui)..."
  cargo build --release --locked -p yt-gui -j 4
fi

BIN_PATH="$ROOT_DIR/target/release/yt-gui"
if [[ ! -f "$BIN_PATH" ]]; then
  echo "ERROR: release binary not found at $BIN_PATH" >&2
  exit 1
fi

rm -rf "$APPDIR"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/vidkatalog/locales" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
  "$DIST_DIR"

if [[ -d "$ROOT_DIR/locales" ]]; then
  cp "$ROOT_DIR"/locales/*.json "$APPDIR/usr/share/vidkatalog/locales/"
fi

cp "$BIN_PATH" "$APPDIR/usr/bin/yt-gui"
chmod +x "$APPDIR/usr/bin/yt-gui"
strip --strip-unneeded "$APPDIR/usr/bin/yt-gui" 2>/dev/null || true

# Bundle local yt-dlp if installed so the AppImage works out of the box
if [[ -x "${HOME}/.local/bin/yt-dlp" ]]; then
  cp "${HOME}/.local/bin/yt-dlp" "$APPDIR/usr/bin/yt-dlp"
  chmod +x "$APPDIR/usr/bin/yt-dlp"
elif command -v yt-dlp >/dev/null 2>&1; then
  cp "$(command -v yt-dlp)" "$APPDIR/usr/bin/yt-dlp"
  chmod +x "$APPDIR/usr/bin/yt-dlp"
fi

cp "$ROOT_DIR/assets/vidkatalog.desktop" "$APPDIR/vidkatalog.desktop"
cp "$ROOT_DIR/assets/vidkatalog.desktop" "$APPDIR/usr/share/applications/vidkatalog.desktop"
cp "$ROOT_DIR/assets/vidkatalog.png" "$APPDIR/vidkatalog.png"
cp "$ROOT_DIR/assets/vidkatalog.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/vidkatalog.png"
cp "$ROOT_DIR/assets/vidkatalog.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/vidkatalog.svg"
ln -sf "vidkatalog.png" "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "${0}")")"
export PATH="${HERE}/usr/bin:${HOME}/.local/bin:${PATH}"
exec "${HERE}/usr/bin/yt-gui" "$@"
EOF
chmod +x "$APPDIR/AppRun"

APPIMAGETOOL_TAG="${APPIMAGETOOL_TAG:-continuous}"
APPIMAGE_RUNTIME_TAG="${APPIMAGE_RUNTIME_TAG:-continuous}"
REQUIRE_CHECKSUMS="${REQUIRE_CHECKSUMS:-0}"

APPIMAGETOOL="${APPIMAGETOOL:-}"
if [[ -z "$APPIMAGETOOL" ]]; then
  if command -v appimagetool >/dev/null 2>&1; then
    APPIMAGETOOL="$(command -v appimagetool)"
  else
    APPIMAGETOOL="$BUILD_DIR/appimagetool-${ARCH}.AppImage"
    if [[ ! -x "$APPIMAGETOOL" ]]; then
      if [[ "$REQUIRE_CHECKSUMS" == "1" && -z "${APPIMAGETOOL_SHA256:-}" ]]; then
        echo "ERROR: APPIMAGETOOL_SHA256 is required when REQUIRE_CHECKSUMS=1" >&2
        exit 1
      fi
      echo "==> Downloading appimagetool (${ARCH}, tag=${APPIMAGETOOL_TAG})..."
      curl -fSL \
        "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_TAG}/appimagetool-${ARCH}.AppImage" \
        -o "$APPIMAGETOOL"
      if [[ -n "${APPIMAGETOOL_SHA256:-}" ]]; then
        echo "${APPIMAGETOOL_SHA256}  ${APPIMAGETOOL}" | sha256sum -c -
      fi
      chmod +x "$APPIMAGETOOL"
    fi
    # Bypass binfmt_misc AppImageLauncher interception on temporary appimagetool binary
    dd if=/dev/zero bs=1 count=3 seek=8 conv=notrunc of="$APPIMAGETOOL" 2>/dev/null || true
  fi
fi

RUNTIME_FILE="${APPIMAGE_RUNTIME_FILE:-$BUILD_DIR/runtime-${ARCH}}"
if [[ ! -f "$RUNTIME_FILE" ]]; then
  if [[ "$REQUIRE_CHECKSUMS" == "1" && -z "${APPIMAGE_RUNTIME_SHA256:-}" ]]; then
    echo "ERROR: APPIMAGE_RUNTIME_SHA256 is required when REQUIRE_CHECKSUMS=1" >&2
    exit 1
  fi
  echo "==> Downloading AppImage type2 runtime (${ARCH}, tag=${APPIMAGE_RUNTIME_TAG})..."
  curl -fSL \
    "https://github.com/AppImage/type2-runtime/releases/download/${APPIMAGE_RUNTIME_TAG}/runtime-${ARCH}" \
    -o "$RUNTIME_FILE"
  if [[ -n "${APPIMAGE_RUNTIME_SHA256:-}" ]]; then
    echo "${APPIMAGE_RUNTIME_SHA256}  ${RUNTIME_FILE}" | sha256sum -c -
  fi
elif [[ -n "${APPIMAGE_RUNTIME_SHA256:-}" ]]; then
  echo "${APPIMAGE_RUNTIME_SHA256}  ${RUNTIME_FILE}" | sha256sum -c -
fi

echo "==> Generating $OUT_APPIMAGE ..."
APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$ARCH" "$APPIMAGETOOL" --appimage-extract-and-run --runtime-file "$RUNTIME_FILE" "$APPDIR" "$OUT_APPIMAGE"
chmod +x "$OUT_APPIMAGE"

echo "==> Done! AppImage created at: $OUT_APPIMAGE"
ls -lh "$OUT_APPIMAGE"

