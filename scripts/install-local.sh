#!/usr/bin/env bash
# Build SoundCraft from this clone and install it for the current user.
#
#   scripts/install-local.sh [--prefix <dir>]
#
# macOS: builds a SoundCraft.app bundle. Linux (including Arch and CachyOS): installs the app,
# the CLI, a desktop entry, icons and the session MIME type under the prefix (default ~/.local).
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

note "Building SoundCraft and SoundCraft CLI (this takes a few minutes the first time)…"
cargo build --release -p soundcraft -p soundcraft-cli --bins

BIN="$ROOT/target/release/soundcraft"
CLI="$ROOT/target/release/soundcraft-cli"
[ -x "$BIN" ] || die "build did not produce $BIN"
[ -x "$CLI" ] || die "build did not produce $CLI"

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
    mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor" "$PREFIX/share/mime/packages"
    install -m 755 "$BIN" "$PREFIX/bin/soundcraft"
    install -m 755 "$CLI" "$PREFIX/bin/soundcraft-cli"
    if [ -d "$ROOT/assets/app-icon/hicolor" ]; then
      cp -R "$ROOT/assets/app-icon/hicolor/." "$PREFIX/share/icons/hicolor/" 2>/dev/null || true
    fi
    if [ -f "$ROOT/packaging/linux/ai.storyteller.soundcraft.desktop" ]; then
      sed "s|^Exec=.*|Exec=$PREFIX/bin/soundcraft %F|" "$ROOT/packaging/linux/ai.storyteller.soundcraft.desktop" > "$PREFIX/share/applications/soundcraft.desktop"
    else
      cat > "$PREFIX/share/applications/soundcraft.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=SoundCraft
Comment=Recording, editing and mixing audio
Exec=$PREFIX/bin/soundcraft %F
Icon=ai.storyteller.soundcraft
Categories=AudioVideo;Audio;Music;
MimeType=application/x-soundcraft-session;
Terminal=false
DESKTOP
    fi
    if [ -f "$ROOT/packaging/linux/ai.storyteller.soundcraft.mime.xml" ]; then
      cp "$ROOT/packaging/linux/ai.storyteller.soundcraft.mime.xml" "$PREFIX/share/mime/packages/soundcraft.xml" 2>/dev/null || true
    fi
    # Refresh the desktop/MIME/icon caches when the tools exist (silently skipped otherwise).
    command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
    command -v update-mime-database >/dev/null && update-mime-database "$PREFIX/share/mime" >/dev/null 2>&1 || true
    command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t -f "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
    note "Installed $PREFIX/bin/soundcraft"
    note "Installed $PREFIX/bin/soundcraft-cli"
    ;;
  *)
    die "this script supports macOS and Linux; on Windows run: cargo build --release -p soundcraft"
    ;;
esac
