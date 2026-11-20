# DAW — architecture

> Status: audit + target architecture. Last updated 2026-11-20.
> The application code is the SoundCraft workspace at version 0.20.1; this document records what it
> actually does today (read from the code, not from its README) and how the DAW interface is meant
> to sit on top of it.

## 1. What exists today

A Cargo workspace (Rust 2024, `rust-version = 1.95`) of small crates with enforced layering, checked
by `cargo xtask layers`. Nothing below the UI knows about egui, so the interface can be replaced —
which is what this project needs.

```
L0  soundcraft-time   soundcraft-midi   soundcraft-video      (standalone)
L1  soundcraft-dsp    soundcraft-clap-host  -vst3-host  -au-host (plugin FFI; the only `unsafe`)
L2  soundcraft-model                                            (the session document)
L3  soundcraft-mix    soundcraft-interchange                    (mix engine, interchange)
L4  soundcraft-engine soundcraft-playback                       (commands/undo, devices)
L5  soundcraft-automation                                       (MCP + control channel)
L6  soundcraft-ui-egui                                          (the interface)
    apps: soundcraft (desktop) · soundcraft-cli · soundcraft-web (wasm)
```

### 1.1 The document

`Session` is plain, `serde`-serialised data and lives in the external `craft-scraft-format` crate
(re-exported by `soundcraft-model`). Fields that matter to the shell:

- `name`, `sample_rate`, `bit_depth`, `frame_rate`, `timecode_start`
- `tempo: TempoMap` (`tempos()`, `tempo_at_tick`, `samples_to_ticks`, `tick_to_samples`)
- `tracks: Vec<Track>` (`id`, `name`, `kind`, `color`, `hidden`, `mixer`, `comments`, playlists)
- `busses`, `outputs`, `markers`, `groups`, `sources`, `videos`
- `edit: EditState` (selection, playhead, tools, modes, zoom, counters, `click`, `countoff`,
  `loop_playback`, `loop_record`, `main_counter`, flags)

`Session::format_position(at, format)` renders positions; `session.folder` is where relative media
paths resolve. Sessions save as `.scraft` JSON plus an `Audio Files/` folder, and there is a bundle
format for the web build.

### 1.2 Commands and undo

Every user action is a `CommandSpec` registered in `crates/engine/src/cmd/` with an id, label, menu
path, shortcut, parameter documentation, an `enabled` predicate and a `run` function.
`Engine::execute(id, params)` dispatches it, catches escaped panics, and pushes the previous
`Arc<Session>` onto the undo history when the document changed. Continuous gestures use
`execute_merged` so a fader drag is one undo step.

The UI is a thin shell: panels read `engine.session()` and act through `engine.execute`. The same ids
are reachable from menus, keyboard, the CLI, the desktop control channel and the MCP server.

**Consequence for DAW:** every new control must be a command or call existing ones. A screen that
mutates `session_mut()` directly would be invisible to undo, to the CLI and to automation, and would
break the project's own rules (`AGENTS.md` §14).

### 1.3 Audio

`soundcraft_mix::MixEngine::render(session, position, frames, out)` renders one block:
clips → trim → inserts → pre-fader sends → fader/mute (automation, VCA, trim) → post-fader sends →
pan → busses → aux inputs → master. Independent strips render in parallel; plugin delay compensation
aligns every path.

`soundcraft_playback::Player` owns the mix engine on the audio thread and receives new session
snapshots over a channel. The audio callback never blocks, allocates in steady state or panics;
`mark_audio_thread`/`on_audio_thread` let other code avoid blocking there.

Device I/O is `cpal`, today opened as **the system default output and default input device only**,
as two separate streams, rendering 512-sample blocks and resampling to the device rate. There is no
device picker, no buffer-size control, no ASIO, no multi-output routing. This is the single largest
technical gap against the brief (audio interface + mixer + multiple outputs).

### 1.4 Plugins, MIDI, video

`soundcraft-clap-host`, `-vst3-host` and `-au-host` scan, create and destroy off the audio thread;
only `process` runs on it. State save/restore goes through insert state in the session. Plugin
windows are native windows on macOS; the docs record that the macOS build's missing entitlement
blocks third-party VST3 in the signed build.

MIDI input uses `midir` (`soundcraft-playback::midi`), with a take recorder in the UI; synthetic MIDI
is available for tests. There is **no MIDI Learn, no device profile and no per-song routing** yet.

Video: the workspace has its own H.264/ProRes/MJPEG decoders and an ISO-BMFF demuxer.

### 1.5 Persistence and recovery

`.scraft` sessions, autosave for crash recovery (`Engine::autosave`, `Autosaver`, `Leftover`),
take files written to disk as they record, background import, and a control channel for agents.

## 2. Target architecture for DAW

The brief asks for a Logic-style shell, a home screen, a library, a floating mixer, Live Mode and a
show file. None of that requires rewriting the engine. It requires:

1. **A shell above the existing windows.** `crates/ui-egui/src/daw/` with `home.rs`, `chrome.rs`,
   `library.rs`, `live.rs`, `showfile.rs`, and `mod.rs` routing between three screens.
2. **State split.** Serde state that survives a restart (`DawState`: screen, startup behaviour,
   library roots and favourites, mixer rectangle, current show path, switch timing) in `UiState`;
   transient state (`Runtime`: scan cache, pending quantised song switch, one-shot flags) in
   `SoundApp`.
3. **No new engine surface for layout.** Transport, tempo, mutes, session loading and export already
   have command ids. A drum-pad kit, MIDI Learn, multi-output routing and a sample marketplace do
   **not**, and need new crates or new commands (see §4).
4. **Screens as modes, not windows.** Home replaces the workspace; Studio is today's Edit/Mix docking
   plus the transport chrome and an optional library panel; Live is its own layout. The Home button
   is always present so a project cannot be lost by navigating.
5. **Floating Mixer** reuses `mix_window::content` inside an `egui::Window` whose rectangle is stored
   in `DawState` and restored at launch. The existing "Mix in a separate native window"
   (`mix_separate`) stays for multi-monitor use; the floating window is the portable version.
6. **Show file** (`.dawshow`, JSON): a list of songs, each with a session path plus performance
   overrides (tempo, muted tracks by name, notes, section, output route). Switching **loads the
   song's session through the `session.open` command**, then applies tempo/mute commands, so undo and
   the control channel see the same operations a user does. Quantised switching (next bar/beat) is a
   pending request evaluated against the transport position each frame.
7. **Library** indexes user-chosen folders on a background pass, caches paths + metadata, and imports
   through the existing background import path. Content packs and licensing metadata need a separate
   manifest format (§4).

### 2.1 Why not replace the UI wholesale

The existing UI is 43k lines with a dock layout, accessibility support, localisation, synthetic-input
testing and screenshot tooling that the project enforces. Replacing it would discard test coverage
and the accessibility work, and the brief's visual goals are achievable through theme tokens plus a
new chrome, home, library and live layer. The engine, model and plugin crates are untouched.

### 2.2 Layering rules for new work

- UI → engine only, through command ids. No new `unsafe`.
- Any behaviour a panel can trigger must also be a command, so the CLI/MCP can do it.
- User-facing strings go through `crate::localization`; English is the key.
- Colours, sizes and fonts come from `theme::Tokens`; no literal colours in new panels.
- New crates (library packs, drum kits, show) must not depend on egui; the UI adapts them.

## 3. Audio device architecture (required before Live Mode can be trusted)

The brief's monitoring/sound-check requirement cannot be met by the default-device path. Target:

| Concern | Current | Target |
|---|---|---|
| Backend choice | `cpal` default | ASIO (Windows) / CoreAudio (macOS) / PipeWire or JACK, then ALSA (Linux) |
| Device selection | none | enumerate, pick input/output, persist per machine |
| Buffer size | 512 fixed | user-set, with reported round-trip latency |
| Outputs | one stereo pair | named output paths with channel counts; per-track/bus routing |
| Input channels | default device, all | per-track channel selection, monitoring, latency compensation |

Design constraints: enumerate/pick off the audio thread; the player keeps receiving session
snapshots; a device change must stop, drain and rebuild the graph without dangling plugin instances;
output routing must be expressed in the session (so a show can carry it), not only in preferences.

## 4. Decisions and open questions

1. **Shell inside `soundcraft-ui-egui`, not a new crate.** It needs panels, theme tokens, dialogs and
   the player; a separate crate would duplicate that plumbing. Revisit if the shell outgrows one
   module tree.
2. **Keep `.scraft` as the project format.** A show references sessions; a project package collects
   dependencies (`file.export_session_text`, bundles). No new container format for now.
3. **Show overrides by track name, not track id.** Ids are per session; names survive editing and are
   what a performer recognises. Renaming a track therefore drops its override — the show editor must
   warn when a name no longer resolves.
4. **Quantised switching is manual and preloaded.** The next song's session is read and decoded
   before the switch point; the switch itself is a command. Never auto-advance.
5. **No Audio Units on Windows/Linux** — `au-host` is macOS-only by construction.
6. **Open:** whether the sampler can host a multi-sample, velocity-layered pad kit without a new
   engine crate, or whether `soundcraft-model` needs a `DrumKit` document. This decides Phase 6.

## 5. Known risks

- Smart App Control on the development machine blocks unsigned executables, so **nothing in this
  workspace can currently be built or run here**. See `DEVELOPMENT.md` §2.
- `soundcraft-model` is a facade over an external crate (`craft-scraft-format`); document changes
  there are cross-project and need coordination.
- The UI test suite pins a lot of behaviour; new screens must be additive and off by default in
  tests (`UiState::default()` must keep rendering the existing Edit window).
