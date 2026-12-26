#!/usr/bin/env bash
# Build the branded single-file Windows installer:
#   $DIST/soundcraft-<version>-windows-<arch>-setup.exe
#
# It embeds the release build of soundcraft.exe and soundcraft-cli.exe and installs SoundCraft for
# the current account: files, Start menu and desktop shortcuts, app registration, an Uninstall
# entry in Windows Settings, and an option to start SoundCraft when the install finishes.
#
# Usage: packaging/windows/setup.sh [--skip-build]   (x64, run from Linux with `cargo xwin`, or from
# Windows under Git Bash/WSL). On Windows, packaging/windows/package.ps1 builds it alongside the
# MSI and the portable zip.
set -euo pipefail
# shellcheck source=../env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../env.sh"

SKIP_BUILD=0
if [[ "${1:-}" == "--skip-build" ]]; then SKIP_BUILD=1; fi

TARGET="${TARGET:-x86_64-pc-windows-msvc}"
ARCH="x64"
BIN="$CARGO_TARGET_DIR/$TARGET/release"
WORK="$CARGO_TARGET_DIR/windows-setup"
PAYLOAD="$WORK/payload"

echo "==> SoundCraft $VERSION for Windows $ARCH (setup exe)"
if [[ "$SKIP_BUILD" = 0 ]]; then
  (cd "$ROOT" && SOUNDCRAFT_REQUIRE_WINRES=1 CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static" \
    cargo xwin build --release --locked -p soundcraft -p soundcraft-cli --target "$TARGET")
fi
for f in soundcraft.exe soundcraft-cli.exe; do
  [[ -f "$BIN/$f" ]] || { echo "error: $BIN/$f not found; build the Windows app first" >&2; exit 1; }
done

rm -rf "$WORK"
mkdir -p "$PAYLOAD"
cp "$BIN/soundcraft.exe" "$BIN/soundcraft-cli.exe" "$PAYLOAD/"
# No portable.txt: an installed copy keeps settings under %APPDATA% like the MSI install does.
copy_docs "$PAYLOAD"

ZIP="$WORK/payload.zip"
python3 - "$PAYLOAD" "$ZIP" <<'PY'
import os, sys, zipfile
src, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for name in sorted(os.listdir(src)):
        path = os.path.join(src, name)
        if os.path.isfile(path):
            z.write(path, name)
with zipfile.ZipFile(out) as z:
    if z.testzip() is not None:
        raise SystemExit("payload zip failed its check")
PY

(cd "$ROOT" && SOUNDCRAFT_REQUIRE_WINRES=1 SOUNDCRAFT_WINDOWS_ZIP="$ZIP" \
  CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static" \
  cargo xwin build --release --locked -p soundcraft-setup --features installer --target "$TARGET")

OUT="$DIST/soundcraft-$VERSION-windows-$ARCH-setup.exe"
cp "$CARGO_TARGET_DIR/$TARGET/release/soundcraft-setup.exe" "$OUT"
echo "wrote $OUT ($(wc -c <"$OUT") bytes, sha256 $(sha256 "$OUT"))"
