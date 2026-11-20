<!-- DAW project document. The upstream SoundCraft roadmap stays at ROADMAP.md. -->

# DAW — roadmap

Ordered by risk, not by visual appeal. Each phase has an exit condition that a reviewer can check
without trusting the author. Effort is in engineer-days for one experienced Rust/audio engineer.

## Phase 0 — Environment (blocking)

**Why:** nothing in the workspace can be compiled on the development machine (see `DEVELOPMENT.md`
§2.1). Every later phase is unverifiable until this is solved.

- [ ] Turn off Smart App Control, or move the build to a machine/VM without it.
- [ ] `cargo build -p soundcraft`, `cargo test -p soundcraft-ui-egui`, `ui_shot` all succeed.
- [ ] Record the baseline: demo song opens, audio plays, CPU and buffer figures noted.

**Exit:** a green baseline build + test run, logged in `FEATURE_STATUS.md`.
**Effort:** 0.5 day (owner action) + 0.5 day (first build).

## Phase 1 — Rebrand and shell skeleton

- [ ] Window title, About, installer metadata say **DAW** (repo/package names may keep their ids).
- [ ] `crates/ui-egui/src/daw/` with `DawState` in `UiState` and `Runtime` in `SoundApp`.
- [ ] Three screens: Home, Studio, Live; the Home button is always reachable; unsaved work is protected
      by routing navigation through the existing save prompt.
- [ ] `UiState::default()` still renders the current Edit window, so the existing test suite passes
      unchanged. The desktop binary opts into the shell at launch.
- [ ] Startup behaviour setting (Home / Studio / Live / last project).

**Exit:** `ui_shot` screenshots of all three screens in the repository; existing UI tests unchanged
and green.
**Effort:** 4–6 days.

## Phase 2 — Logic-style chrome and theme

- [ ] Transport bar: position, tempo (editable, `event.tempo`), signature, play/stop/record/pause,
      cycle, click, count-in, mixer toggle, device status.
- [ ] Theme tokens retuned to the reference screenshots; light variant kept; accent colour, density
      and font scale exposed in Settings.
- [ ] Track headers and regions restyled through tokens (no structural change).
- [ ] Keyboard shortcuts documented and rebindable for the new controls.

**Exit:** side-by-side screenshots against the supplied references; contrast checked for text and
controls; no literal colours left in the new panels.
**Effort:** 5–8 days.

## Phase 3 — Floating Mixer and workspace persistence

- [ ] Mixer in a resizable floating window, draggable, geometry saved and restored, multiple monitors.
- [ ] Independent show/hide; the existing separate native window still works.
- [ ] Saved workspace layouts (named), restoring panel sizes and floating rectangles.

**Exit:** move/resize/close the mixer, restart, confirm geometry; second monitor check by hand.
**Effort:** 3–4 days.

## Phase 4 — Browser / Library

- [ ] Folder roots, background scan, search, categories, favourites, import to track at playhead.
- [ ] Preview playback through the existing sampler/preview path.
- [ ] Pack manifest format with source, creator, licence, attribution and download URL; installed vs
      available vs user-imported clearly separated.
- [ ] Download/install/remove/update packs outside the project folder; projects reference the library.

**Exit:** scanning 10k files does not stall the UI; a project referencing a missing pack reports it.
**Effort:** 8–12 days.

## Phase 5 — Audio devices, routing and monitoring

- [ ] Device enumeration and selection (input/output), buffer size, reported latency.
- [ ] Backends: WASAPI/ASIO, CoreAudio, PipeWire/JACK/ALSA behind one interface in `crates/playback`.
- [ ] Named output paths with channel counts in the session; per-track and per-bus routing.
- [ ] Sound-check mode: A/B between monitor and PA paths, independent gains, meters, emergency mute,
      confirmation for routing changes.
- [ ] Input monitoring and latency compensation verified with a loopback measurement.

**Exit:** documented loopback latency; routing survives save/reopen; no clicks on device change.
**Effort:** 15–25 days, hardware-dependent.

## Phase 6 — MIDI devices and Learn

- [ ] Device list with connection state, hot-plug, channel filters, per-device profiles.
- [ ] MIDI Learn on every command parameter; mappings stored globally, per project and per show.
- [ ] Per-song device activation and track routing (feeds Phase 8).

**Exit:** two devices mapped simultaneously; unplug/replug recovers; mappings survive restart.
**Effort:** 10–14 days.

## Phase 7 — Instruments, kits and content

- [ ] Audit the sampler's multi-sample and velocity support; add a `DrumKit` model if needed.
- [ ] Velocity layers, round-robin, choke groups, per-pad gain/pan/pitch/effects, MIDI note mapping,
      kit import/export.
- [ ] Tabla collection: licensed individual strokes across velocity layers; pad layout and kit presets.
- [ ] Original presets inspired by broad sonic characteristics (no sampled commercial recordings).
- [ ] Instrument development path so presets/kits can be added without rebuilding the app.

**Exit:** a kit saved in one project opens in another; every sample has a licence row.
**Effort:** 15–20 days (content acquisition dominates).

## Phase 8 — Live Mode

- [ ] `.dawshow` file: songs, sections, notes, tempo, session path, overrides.
- [ ] Show editor: add/remove/reorder, per-song settings, save/load.
- [ ] Manual switching only: click, keys, MIDI; immediate / next bar / next beat.
- [ ] Preload the next session; apply tempo, mutes and routing on switch; stop stuck notes; tails kept
      where configured.
- [ ] Performance layout: large song names, current song, device and output status, quick mixer.
- [ ] Drum-pad-only project mode reusing the same kit and routing.

**Exit:** a three-song show with distinct instruments and mutes switches correctly, with no audio
dropout, verified by hand and by a synthetic-transport test.
**Effort:** 15–20 days.

## Phase 9 — Plugins, project portability, distribution

- [ ] Verify VST3/CLAP/AU end to end (including the macOS entitlement gap) and report what actually
      loads; add crash isolation only where it is proven needed.
- [ ] Project packages: collect media, report missing content/plugins, versioned format, backups.
- [ ] CI release builds for Windows/macOS/Linux, checksums, installers, macOS one-line installer.

**Exit:** a package opens on a clean machine and lists exactly what is missing.
**Effort:** 10–15 days.

## Explicitly out of scope for now

- A commercial sample marketplace with payments.
- Cloud sync, collaboration, mobile apps.
- Rewriting the mix engine or the plugin hosts.
