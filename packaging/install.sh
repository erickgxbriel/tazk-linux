#!/usr/bin/env sh
set -eu

PREFIX="${PREFIX:-$HOME/.local}"
SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"

BIN_SRC="$SCRIPT_DIR/tazk"
if [ ! -f "$BIN_SRC" ] && [ -f "$SCRIPT_DIR/../target/release/tazk" ]; then
    BIN_SRC="$SCRIPT_DIR/../target/release/tazk"
fi

ASSETS_DIR="$SCRIPT_DIR/assets"
if [ ! -d "$ASSETS_DIR" ] && [ -d "$SCRIPT_DIR/../assets" ]; then
    ASSETS_DIR="$SCRIPT_DIR/../assets"
fi

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$PREFIX/bin/tazk" \
          "$PREFIX/share/applications/tazk.desktop" \
          "$PREFIX/share/icons/hicolor/64x64/apps/tazk.png" \
          "$PREFIX/share/icons/hicolor/128x128/apps/tazk.png" \
          "$PREFIX/share/icons/hicolor/256x256/apps/tazk.png" \
          "$PREFIX/share/icons/hicolor/scalable/apps/tazk.svg"
    echo "Removed Tazk from $PREFIX"
    exit 0
fi

if [ ! -f "$BIN_SRC" ]; then
    echo "Error: tazk binary not found. Build with 'cargo build --release' first." >&2
    exit 1
fi

install -Dm755 "$BIN_SRC" "$PREFIX/bin/tazk"
install -Dm644 "$ASSETS_DIR/tazk.desktop" "$PREFIX/share/applications/tazk.desktop"
install -Dm644 "$ASSETS_DIR/tazk-icon-64.png" "$PREFIX/share/icons/hicolor/64x64/apps/tazk.png"
install -Dm644 "$ASSETS_DIR/tazk-icon-128.png" "$PREFIX/share/icons/hicolor/128x128/apps/tazk.png"
install -Dm644 "$ASSETS_DIR/tazk.png" "$PREFIX/share/icons/hicolor/256x256/apps/tazk.png"
install -Dm644 "$ASSETS_DIR/tazk.svg" "$PREFIX/share/icons/hicolor/scalable/apps/tazk.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed Tazk to $PREFIX"
