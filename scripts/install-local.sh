#!/usr/bin/env bash
# Build SoundCraft from this clone and install it for the current user.
#
#   scripts/install-local.sh [--prefix <dir>]
#
# macOS: builds a SoundCraft.app bundle. Linux: installs the binary, a desktop entry and an icon.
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
    APP="$DEST/SoundCraft.app"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cp "$BIN" "$APP/Contents/MacOS/soundcraft"
    if [ -f "$ROOT/packaging/macos/Info.plist.in" ]; then
      sed -e 's/@APP_NAME@/SoundCraft/g' -e 's/@APP_BUNDLE@/ai.storyteller.soundcraft/g' -e "s/@APP_VERSION@/$(cargo metadata --format-version 1 --no-deps 2>/dev/null | sed -n 's/.*"version":"\([^"]*\)".*/\1/p' | head -1)/g" \
        "$ROOT/packaging/macos/Info.plist.in" > "$APP/Contents/Info.plist"
    else
      cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>SoundCraft</string>
  <key>CFBundleExecutable</key><string>soundcraft</string>
  <key>CFBundleIdentifier</key><string>ai.storyteller.soundcraft</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    fi
    cp "$ROOT/assets/app-icon/hicolor/256x256/apps/ai.storyteller.soundcraft.png" "$APP/Contents/Resources/" 2>/dev/null || true
    xattr -dr com.apple.quarantine "$APP" 2>/dev/null || true
    note "Installed $APP"
    ;;
  Linux)
    PREFIX="${PREFIX:-$HOME/.local}"
    mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/256x256/apps"
    install -m 755 "$BIN" "$PREFIX/bin/soundcraft"
    cp "$ROOT/assets/app-icon/hicolor/256x256/apps/ai.storyteller.soundcraft.png" "$PREFIX/share/icons/hicolor/256x256/apps/soundcraft.png" 2>/dev/null || true
    cat > "$PREFIX/share/applications/soundcraft.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=SoundCraft
Comment=Recording, editing and mixing audio
Exec=$PREFIX/bin/soundcraft %F
Icon=soundcraft
Categories=AudioVideo;Audio;Music;
MimeType=application/x-soundcraft-session;
Terminal=false
DESKTOP
    note "Installed $PREFIX/bin/soundcraft"
    ;;
  *)
    die "this script supports macOS and Linux; on Windows run: cargo build --release -p soundcraft"
    ;;
esac
