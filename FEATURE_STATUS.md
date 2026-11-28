# DAW — feature status

Honest status as of **2026-11-20**, on SoundCraft 0.20.1 (`85623f2`) plus the DAW shell built this
session. "Present" now means the code exists **and** the workspace builds and its tests pass on this
machine. "(unverified)" still marks upstream features that exist in the code but were not exercised
by hand here — imported sessions, plugin hosting and audio I/O need hardware nobody drove this
session. Everything claimed below was checked with `cargo build`, `cargo test` and `ui_shot`
(`DEVELOPMENT.md` §2).

Legend: **Present** · **Partial** · **Missing** · **Blocked** (cannot be verified here)

## Build and verification

| Item | Status | Evidence |
|---|---|---|
| Workspace builds on this machine | **Present** | `cargo build -p soundcraft` (Smart App Control is off now) |
| Test suite runs here | **Present** | `cargo test -p soundcraft-ui-egui`: 663 passed, 0 failed |
| Offscreen UI screenshots (`ui_shot`) | **Present** | `design/screens/{home,studio,live,studio-mixer}.png`, rendered from the real UI |
| Baseline performance figures | **Missing** | no audio-device benchmark has been run |

## Studio mode

| Requested | Status | Notes |
|---|---|---|
| Multitrack audio recording | **Present** (unverified) | recorder writes to disk as it records |
| MIDI recording | **Present** (unverified) | `soundcraft-playback::midi`, takes in the UI; a pass records on the selected track (arming it and disarming other MIDI tracks), and a take over existing material goes on a playlist of its own instead of clearing it |
| Audio/MIDI import, export | **Present** (unverified) | background import, MIDI import/export commands |
| Trim, split, join, duplicate, loop, fades | **Present** (unverified) | edit commands + gestures |
| Time stretch / pitch shift | **Partial** | clip elastic properties and pitch commands exist; quality unverified |
| Quantize, snap, grid modes | **Present** (unverified) | edit modes and grid commands |
| Track groups, folders, VCAs | **Present** (unverified) | model + mixer |
| Automation, tempo/meter maps, markers | **Present** (unverified) | automation lanes, tempo ruler |
| Piano roll | **Present** (unverified) | `panels/midi_editor.rs` plus MIDI windows |
| Step sequencer | **Missing** | no step-sequencer view in the code |
| Audio editor (destructive-style tools) | **Partial** | clip gain/fades/AudioSuite processing; no dedicated sample editor |
| Undo/redo | **Present** (unverified) | 64-step session snapshots |
| Logic-style main window | **Partial** | Logic's neutral greys and one system blue across the shell, control bar, playlist, headers and Mix strips. Regions are filled with the track colour and inked in near-white; edit-mode cells are a tint of their own mode colour with a hairline; the Studio track header is Logic-compact (8 pt colour bar, name at the left, a tight record/input/solo/mute row, freeze, voice and patch on one detail row, automation and view pinned along the bottom). The Mix strip is Logic's too: colour bar and name plate on top with the patch under it, inserts and sends as stacked slot grids (a soft grey face and a hairline, never a black well), then I/O, group, pan, keys, the fader block and the volume readout. I/O, group and automation are Logic's plain rows — the value on the strip, a hairline under it and a small chevron, not boxed keys — the popup faders keep their dB scale clear of the cap instead of running it under the fader, and a clicked fader takes the arrow keys (1 dB a press, a tenth with Shift) beside its drag without holding the keyboard from the app's shortcuts. The fader block is Logic's: a wide cap in a slim groove with the meter bonded to its right edge and spanning the travel, a single unity notch instead of the old Pro Tools column of dB numbers, and the value in the readout. The patch appears once per strip — under the name when the instrument slot is hidden, and in that slot when it is shown. Still SoundCraft-shaped: dialogs and menus are stock egui |
| Home screen | **Present** | `daw/home.rs`: icon rail, session sidebar, hero, six action cards (new/open/import/Studio/Live/Mixer), one-tap track quick-add, recent projects |
| Left browser/library | **Missing** | design prototype only |
| Floating mixer window | **Present** | `daw/mixer.rs`: resizable window reusing the Mix strips, geometry kept in `ui.daw.mixer_rect` |

## Mixing and effects

| Requested | Status | Notes |
|---|---|---|
| Channel strip, fader, pan, mute/solo, phase | **Present** (unverified) | `mix_window` |
| Inserts, sends, buses, sidechain | **Partial** | inserts/sends/buses exist, with an **FX** key on every track header that lists the track's effects (open or remove) and the ones to add, plus a plain-language **Add effect** list on the DAW bar and every track's menu; both fill the next free insert and open it; sidechain routing needs checking |
| Built-in processors (EQ, comp, limiter, gate, reverb, delay, …) | **Present** (unverified) | 27 built-in processors per `docs/roadmap.md` |
| Multiple physical outputs | **Missing** | device I/O is one default pair |
| Export WAV/AIFF/FLAC, stems, mono/stereo | **Present** (unverified) | bounce commands; MP3 not supported by the encoder set |

## Hardware

| Requested | Status | Notes |
|---|---|---|
| Device selection, buffer size | **Missing** | cpal default devices, fixed 512-sample blocks |
| ASIO / WASAPI / CoreAudio / PipeWire / JACK | **Missing** | cpal default backend only; no backend picker |
| MIDI device discovery | **Present** (unverified) | `midir` input list; Setup › Playback Engine … lists devices with on/off and Test; a new track binds its device in the **MIDI In** column, and clicking a track points the keyboard (and monitoring) at it |
| MIDI Learn | **Missing** | no mapping layer |
| Per-song MIDI routing | **Missing** | no show model |
| Sound check / monitor vs PA routing | **Missing** | needs Phase 5 |

## Content and instruments

| Requested | Status | Notes |
|---|---|---|
| Built-in instruments/synthesizers | **Partial** | sampler + instrument slots; range unverified |
| Sample library manager | **Missing** | no library, no pack manifests |
| Online pack browser with licensing | **Missing** | design only |
| Tabla collection, velocity layers, round-robin | **Missing** | needs Phase 7 |
| Custom drum kits with pad layout | **Missing** | no kit document |
| Drum-pad performance project | **Missing** | design only |

## Live mode

| Requested | Status | Notes |
|---|---|---|
| Show file and song list | **Present** | `.dawshow` JSON (`daw/showfile.rs`), example in `docs/examples/example.dawshow` |
| Per-song instrument/MIDI/mix configuration | **Partial** | tempo, mutes and solos are recalled per song by track name; per-song instruments and MIDI routing are not built |
| Manual switching, quantised to bar/beat | **Partial** | manual only (row click, Next/Previous, `daw.show_next`); no bar/beat quantise window |
| Preload and gapless transition | **Missing** | a song switch opens its session synchronously |
| Live performance layout | **Present** | `daw/live.rs`: shared DAW bar, show header with open/add/save, setlist rows with the loaded song marked, now/next footer |

## Plugins and projects

| Requested | Status | Notes |
|---|---|---|
| CLAP hosting | **Present** (unverified) | `crates/clap-host` |
| VST3 hosting | **Partial** | host crate exists; macOS signed build lacks the entitlement |
| AU hosting | **Present** on macOS only | `crates/au-host` |
| Plugin scanning/state/presets | **Present** (unverified) | insert state in the session, user preset folder |
| Crash isolation | **Missing** | not implemented |
| Autosave, crash recovery | **Present** (unverified) | `Engine::autosave`, recovery dialog |
| Project packages / missing media report | **Partial** | missing-source reporting exists; collection is limited |

## Delivered in this working session

| Item | Status | Where |
|---|---|---|
| Repository cloned and audited | **Done** | `ARCHITECTURE.md`, `FEATURE_STATUS.md` |
| Product name and brand assets | **Done** | `design/brand/`, DAW bar, app menu, window title, About |
| Design tokens (dark/light/accent/density) | **Done** | `design/brand/tokens.css`, `theme.rs` |
| Named palettes: Bright (default), Dark, Light, QWorkspace, Midnight, System | **Done, tested** | `theme.rs` (`Palette`, `Tokens::BRIGHT`/`QWORKSPACE`/`MIDNIGHT`) |
| MIDI keyboard strip: detect device, one-click keyboard sound, playable on-screen keys, ◀ ▶ sound stepper; drum-kit and synthesised-tabla picker with on-screen pads | **Done, builds on Windows** | `daw/keyboard.rs`, `panels/windows.rs`, `dsp/plugins/drums.rs` |
| Drum step grid: one row per kit pad, a sixteenth per step, click to place or remove a hit (808 and Phonk kits with a gliding sub kick and the 808 cowbell) | **Done, builds on Windows** | `panels/drum_grid.rs`, wired from `panels/midi_editor.rs` |
| Per-track MIDI devices: **MIDI In** column when making tracks, a device bound at creation, any number of devices ticked per track, keyboard and on-screen keys routed to the selected track(s) on a header or clip click, multi-select layering, each track with its own instrument and inserts | **Done, builds on Windows and tested headless** | `engine/src/cmd/track.rs`, `model/src/midi_input.rs`, `dialogs/new_tracks.rs`, `mix_window/routing.rs`, `daw/keyboard.rs`, `app/midi.rs` |
| Volume slider and pan knob in tall track headers | **Done, tested** | `edit_window/header.rs` |
| Original icon family (24-unit grid, rounded strokes) replacing the inherited set | **Done, tested** | `icons.rs`, `daw/chrome.rs` |
| User manual kept current with each change | **Done** | `docs/manual.md`, `AGENTS.md` |
| Interactive interface prototype (Home/Studio/Live/Mixer) | **Done, reviewed in a browser** | `design/prototype/index.html` |
| DAW shell: screens, state, command routing | **Done, tested** | `crates/ui-egui/src/daw/mod.rs` |
| Home screen | **Done, screenshotted** | `daw/home.rs` → `design/screens/home.png` |
| Studio bar over the Edit/Mix window | **Done, screenshotted** | `daw/chrome.rs` → `design/screens/studio.png` |
| Floating Mixer with saved geometry | **Done, screenshotted** | `daw/mixer.rs` → `design/screens/studio-mixer.png` |
| Live mode and `.dawshow` show files | **Done, screenshotted** | `daw/live.rs`, `daw/showfile.rs` → `design/screens/live.png` |
| Shell commands for the CLI, MCP and control channel | **Done, tested** | `ui.screen`, `ui.daw_start`, `window.mixer_float`, `daw.show_*` |
| pt-BR catalog entries for every new string | **Done, tested** | `locales/pt-BR/mod.rs` |
| Devices/buffer selection, MIDI Learn, library, kits, mixdown formats | **Not started** | `docs/daw-roadmap.md` phases 3-7 |

## Known issues carried over from upstream

- Device I/O cannot select devices or buffer sizes; no ASIO.
- macOS signed build cannot load third-party VST3 (missing entitlement).
- Bus bounce and aux latency bugs are recorded in `docs/roadmap.md` with open PRs.
- Sources are decoded whole into memory; large libraries are not streamed.
