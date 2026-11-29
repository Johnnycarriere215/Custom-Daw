# Installing SoundCraft

SoundCraft is the application built from this workspace. Published builds are on the
[releases page](https://github.com/storytold/soundcraft/releases); the instructions below also cover
installing from a clone.

## 1. Requirements

| Platform | Needs |
|---|---|
| Windows 10/11 | Rust 1.95+, MSVC build tools ("Desktop development with C++"), WebView not required |
| macOS 12+ | Rust 1.95+, Xcode command-line tools; Apple Silicon and Intel |
| Linux | Rust 1.95+, ALSA headers (`libasound2-dev` / `alsa-lib-devel`), PipeWire or JACK for low latency |

An external audio interface is supported through the system driver. **SoundCraft currently opens the
system default input and output devices only** — device and buffer-size selection is Phase 5 of
`docs/daw-roadmap.md`, not implemented.

## 2. Build from a clone

```bash
git clone https://github.com/storytold/soundcraft.git
cd soundcraft
cargo build --release -p soundcraft
./target/release/soundcraft --demo        # Windows: target\release\soundcraft.exe --demo
```

Run without `--demo` to start with an empty session.

### Windows: Smart App Control

If the build fails with

```
An Application Control policy has blocked this file. (os error 4551)
```

Smart App Control is on and is refusing Cargo's build scripts. Turn it off (Windows Security → App &
browser control → Smart App Control → Off) or build on another machine. Microsoft documents that
re-enabling it requires reinstalling Windows, so this is a decision for the machine's owner. See
`DEVELOPMENT.md` §2.1.

## 3. Install scripts

Both scripts are in `scripts/`. Neither contains or asks for a GitHub token; a private release needs
the user's own authenticated download (see §4).

### macOS — download a release and install it

```bash
scripts/install-macos.sh 0.21.0
```

It downloads `soundcraft-<version>-macos-<arch>.dmg` and `SHA256SUMS` from the release, verifies the
checksum, mounts the image, copies `SoundCraft.app` to `/Applications`, and unmounts. It refuses to
continue when the checksum does not match or the release is missing. Use `--url <base-url>` for a mirror.

### macOS / Linux — install from a clone

```bash
scripts/install-local.sh
```

Builds the release binary, then installs:
- macOS: a `SoundCraft.app` bundle in `/Applications` (created from the packaging template).
- Linux: `~/.local/bin/daw` plus a desktop entry and icon under `~/.local/share`.

Use `--prefix <dir>` to install elsewhere. It never uses `sudo`; installing to a system prefix is the
operator's choice.

## 4. Private releases

A private repository's release assets need authentication. GitHub's API accepts a token:

```bash
export GITHUB_TOKEN=...            # your own token, with `repo` scope; never commit it
curl -L -H "Authorization: Bearer $GITHUB_TOKEN" \
     -H "Accept: application/vnd.github+json" \
     -o soundcraft.zip https://api.github.com/repos/<owner>/<repo>/releases/tags/v0.20.2/assets/<asset-id>
```

`install-macos.sh` honours `GITHUB_TOKEN` if it is set in the environment and never prints it.

## 5. First run

1. The Home screen appears (Settings → Startup chooses Home, Studio, Live or last project).
2. Open **Settings → Audio** once device selection ships; today the system default device is used.
3. Set the sample rate to match the interface (48 kHz is the default).
4. Record-arm a track and check input metering in the Mixer before recording.

## 6. Project and content locations

| What | Where |
|---|---|
| Sessions | wherever you save them (`.scraft` + `Audio Files/`) |
| Recordings | next to the session, in `Audio Files/`; unsaved sessions use a temporary folder |
| Autosave / recovery | the application config folder, `autosave/` |
| Preferences | the application config folder, `ui.json` |
| Plugin presets | the application config folder, `presets/` |

## 7. Uninstall

Remove the application bundle or binary and, if you want the settings gone, the config folder. Project
folders and recordings are never touched by uninstalling.
