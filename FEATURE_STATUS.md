# DAW — feature status

Honest status as of **2026-11-20**, after reading the cloned source (SoundCraft 0.20.1, commit
`85623f2`). "Present" means the code exists and the project's own docs/tests claim it works; it does
**not** mean it was run here, because nothing can be built on this machine yet (`DEVELOPMENT.md` §2.1).

Legend: **Present** · **Partial** · **Missing** · **Blocked** (cannot be verified here)

## Build and verification

| Item | Status | Evidence |
|---|---|---|
| Workspace builds on this machine | **Blocked** | Smart App Control blocks Cargo build scripts (`os error 4551`) |
| Test suite runs here | **Blocked** | same |
| Offscreen UI screenshots (`ui_shot`) | **Blocked** | needs a build |
| Baseline performance figures | **Missing** | cannot run |

## Studio mode

| Requested | Status | Notes |
|---|---|---|
| Multitrack audio recording | **Present** (unverified) | recorder writes to disk as it records |
| MIDI recording | **Present** (unverified) | `soundcraft-playback::midi`, takes in the UI |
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
| Logic-style main window | **Missing** | current UI is Pro Tools-shaped; design prototype only |
| Home screen | **Missing** | design prototype only |
| Left browser/library | **Missing** | design prototype only |
| Floating mixer window | **Partial** | Mix can live in a separate native window; no saved-geometry floating window |

## Mixing and effects

| Requested | Status | Notes |
|---|---|---|
| Channel strip, fader, pan, mute/solo, phase | **Present** (unverified) | `mix_window` |
| Inserts, sends, buses, sidechain | **Partial** | inserts/sends/buses exist; sidechain routing needs checking |
| Built-in processors (EQ, comp, limiter, gate, reverb, delay, …) | **Present** (unverified) | 27 built-in processors per `docs/roadmap.md` |
| Multiple physical outputs | **Missing** | device I/O is one default pair |
| Export WAV/AIFF/FLAC, stems, mono/stereo | **Present** (unverified) | bounce commands; MP3 not supported by the encoder set |

## Hardware

| Requested | Status | Notes |
|---|---|---|
| Device selection, buffer size | **Missing** | cpal default devices, fixed 512-sample blocks |
| ASIO / WASAPI / CoreAudio / PipeWire / JACK | **Missing** | cpal default backend only; no backend picker |
| MIDI device discovery | **Partial** | `midir` input list exists; no device manager UI |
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
| Show file and song list | **Missing** | designed in `ARCHITECTURE.md` §2, not implemented |
| Per-song instrument/MIDI/mix configuration | **Missing** | requires Phase 6 + 8 |
| Manual switching, quantised to bar/beat | **Missing** | designed |
| Preload and gapless transition | **Missing** | designed |
| Live performance layout | **Missing** | design prototype only |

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
| Product name and brand assets | **Done** | `design/brand/` |
| Design tokens (dark/light/accent/density) | **Done** | `design/brand/tokens.css` |
| Interactive interface prototype (Home/Studio/Live/Mixer) | **Done, reviewed in a browser** | `design/prototype/index.html` + PNGs |
| Architecture, development, roadmap, installation, attribution docs | **Done** | repository root |
| Application code changes | **None** | blocked: the workspace cannot be compiled or tested here |

## Known issues carried over from upstream

- Device I/O cannot select devices or buffer sizes; no ASIO.
- macOS signed build cannot load third-party VST3 (missing entitlement).
- Bus bounce and aux latency bugs are recorded in `docs/roadmap.md` with open PRs.
- Sources are decoded whole into memory; large libraries are not streamed.
