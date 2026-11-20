#!/usr/bin/env bash
# Build DAW from this clone and install it for the current user.
#
#   scripts/install-local.sh [--prefix <dir>]
#
# macOS: builds a DAW.app bundle. Linux: installs the binary, a desktop entry and an icon.
# Windows is not handled here; use `cargo build --release -p soundcraft` and run the .exe.
set -euo pipefail

die() { printf 'error: %s\n' "$*" >&2; exit 1; }
note() { printf '%s\n' "$*"; }

PREFIX=""
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) PREFIX="${2:-}"; [ -n "$PREFIX" ] || die "--prefix needs a value"; shift 2 ;;
    *) die "unknown argument: $1" ;;
  esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
command -v cargo >/dev/null || die "cargo is not installed (https://rustup.rs)"

note "Building (this takes a few minutes the first time)…"
cargo build --release -p soundcraft

BIN="$ROOT/target/release/soundcraft"
[ -x "$BIN" ] || die "build did not produce $BIN"

case "$(uname -s)" in
  Darwin)
    DEST="${PREFIX:-/Applications}"
    mkdir -p "$DEST"
    APP="$DEST/DAW.app"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cp "$BIN" "$APP/Contents/MacOS/DAW"
    if [ -f "$ROOT/packaging/macos/Info.plist.in" ]; then
      sed -e 's/@APP_NAME@/DAW/g' -e 's/@APP_BUNDLE@/ai.storyteller.daw/g' -e 's/@APP_VERSION@/0.21.0/g' \
        "$ROOT/packaging/macos/Info.plist.in" > "$APP/Contents/Info.plist"
    else
      cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>DAW</string>
  <key>CFBundleExecutable</key><string>DAW</string>
  <key>CFBundleIdentifier</key><string>ai.storyteller.daw</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    fi
    cp "$ROOT/design/brand/daw-mark.svg" "$APP/Contents/Resources/" 2>/dev/null || true
    xattr -dr com.apple.quarantine "$APP" 2>/dev/null || true
    note "Installed $APP"
    ;;
  Linux)
    PREFIX="${PREFIX:-$HOME/.local}"
    mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/scalable/apps"
    install -m 755 "$BIN" "$PREFIX/bin/daw"
    cp "$ROOT/design/brand/daw-mark.svg" "$PREFIX/share/icons/hicolor/scalable/apps/daw.svg"
    cat > "$PREFIX/share/applications/daw.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=DAW
Comment=Studio production and live performance
Exec=$PREFIX/bin/daw %F
Icon=daw
Categories=AudioVideo;Audio;Music;
MimeType=application/x-daw-session;
Terminal=false
DESKTOP
    note "Installed $PREFIX/bin/daw"
    ;;
  *)
    die "this script supports macOS and Linux; on Windows run: cargo build --release -p soundcraft"
    ;;
esac
