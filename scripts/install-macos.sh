#!/usr/bin/env bash
# Install SoundCraft from a published release on macOS.
#
#   scripts/install-macos.sh <version> [--url <base-url>] [--app-dir <dir>]
#
# Downloads soundcraft-<version>-macos-<arch>.dmg and SHA256SUMS, verifies the checksum, mounts the image and
# copies the application into /Applications. No GitHub credential is embedded: for a private release,
# export GITHUB_TOKEN before running and the download is authorised with it, without printing it.
set -euo pipefail

REPO_DEFAULT="storytold/soundcraft"
APP_NAME="SoundCraft.app"
APP_DIR="/Applications"
BASE_URL=""

die() { printf 'error: %s\n' "$*" >&2; exit 1; }
note() { printf '%s\n' "$*"; }

VERSION="${1:-}"
[ -n "$VERSION" ] || die "usage: $0 <version> [--url <base-url>] [--app-dir <dir>]"
shift || true

while [ $# -gt 0 ]; do
  case "$1" in
    --url) BASE_URL="${2:-}"; [ -n "$BASE_URL" ] || die "--url needs a value"; shift 2 ;;
    --app-dir) APP_DIR="${2:-}"; [ -n "$APP_DIR" ] || die "--app-dir needs a value"; shift 2 ;;
    --repo) REPO_DEFAULT="${2:-}"; shift 2 ;;
    *) die "unknown argument: $1" ;;
  esac
done

[ "$(uname -s)" = "Darwin" ] || die "this installer is for macOS"

case "$(uname -m)" in
  arm64) ARCH="arm64" ;;
  x86_64) ARCH="x64" ;;
  *) die "unsupported architecture: $(uname -m)" ;;
esac

if [ -z "$BASE_URL" ]; then
  BASE_URL="https://github.com/${REPO_DEFAULT}/releases/download/v${VERSION}"
fi

ASSET="soundcraft-${VERSION}-macos-${ARCH}.dmg"
WORK="$(mktemp -d)"
MOUNT=""
cleanup() {
  if [ -n "$MOUNT" ] && [ -d "$MOUNT" ]; then hdiutil detach "$MOUNT" -quiet || true; fi
  rm -rf "$WORK"
}
trap cleanup EXIT

auth=()
if [ -n "${GITHUB_TOKEN:-}" ]; then
  auth=(-H "Authorization: Bearer ${GITHUB_TOKEN}")
fi

note "Downloading ${ASSET} from ${BASE_URL}"
curl -fL --retry 3 --retry-delay 2 "${auth[@]}" -o "${WORK}/${ASSET}" "${BASE_URL}/${ASSET}" \
  || die "download failed (a private release needs GITHUB_TOKEN in the environment)"
curl -fL --retry 3 --retry-delay 2 "${auth[@]}" -o "${WORK}/SHA256SUMS" "${BASE_URL}/SHA256SUMS" \
  || die "could not download SHA256SUMS; refusing to install an unverified file"

expected="$(cd "$WORK" && grep -E "[ *]${ASSET}\$" SHA256SUMS | awk '{print $1}' | head -n 1)"
[ -n "$expected" ] || die "SHA256SUMS has no entry for ${ASSET}"
actual="$(shasum -a 256 "${WORK}/${ASSET}" | awk '{print $1}')"
[ "$expected" = "$actual" ] || die "checksum mismatch for ${ASSET} (expected ${expected}, got ${actual})"
note "Checksum verified."

MOUNT="$(hdiutil attach "${WORK}/${ASSET}" -nobrowse -readonly | awk 'END {print $NF}')"
[ -n "$MOUNT" ] || die "could not mount the disk image"
[ -d "${MOUNT}/${APP_NAME}" ] || die "${APP_NAME} is not in the disk image"

if [ -d "${APP_DIR}/${APP_NAME}" ]; then
  note "Replacing ${APP_DIR}/${APP_NAME}"
  rm -rf "${APP_DIR:?}/${APP_NAME}"
fi
cp -R "${MOUNT}/${APP_NAME}" "${APP_DIR}/"
xattr -dr com.apple.quarantine "${APP_DIR}/${APP_NAME}" 2>/dev/null || true

note "Installed ${APP_DIR}/${APP_NAME}"
note "Open it with: open '${APP_DIR}/${APP_NAME}'"
