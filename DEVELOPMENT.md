# SoundCraft — development guide

## 1. Layout

```
apps/soundcraft          desktop binary (eframe), native menu, control server, logging
apps/soundcraft-cli      headless CLI, MCP server, conversion, parity reports
apps/soundcraft-web      wasm entry point
crates/time              timebases, tempo map, grid
crates/midi              Standard MIDI Files, note model
crates/model             session document facade (craft-scraft-format)
crates/mix               mix engine shared by playback and bounce
crates/engine            commands, undo, editing, import/export, bounce
crates/playback          cpal device I/O, recorder, MIDI input, plugin runtime
crates/dsp               processors, meters, FFT, pan
crates/clap-host vst3-host au-host   plugin hosts (the only `unsafe`)
crates/ui-egui           the interface (panels, dialogs, docking, theme, localisation)
design/                  brand tokens, prototype, screenshots (this project)
docs/                    architecture, parity, releasing, control protocol, MCP
```

`cargo xtask layers` enforces the layering. `cargo xtask parity` regenerates the menu parity report.

## 2. Building

The workspace declares Rust 1.95 or later; the desktop UI needs that because of the pinned craft-libs
crates.

```bash
git clone <your fork> && cd soundcraft-src
cargo build -p soundcraft            # debug
cargo run   -p soundcraft -- --demo  # opens the demo song
```

Linux also needs ALSA headers (`libasound2-dev`, `alsa-lib-devel`).

### 2.1 This machine cannot build the workspace

The development machine (Windows, this checkout) has **Smart App Control enforced**
(`HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy\VerifiedAndReputablePolicyState = 1`,
`CodeIntegrityPolicyEnforcementStatus = 2`). It refuses to execute unsigned binaries it does not
recognise, and Cargo's own build scripts are refused:

```
error: failed to run custom build command for `num-traits v0.2.19`
Caused by: could not execute process `…\target\debug\build\num-traits\…\out\build_script_build`
Caused by: An Application Control policy has blocked this file. (os error 4551)
```

Reproduced with `num-traits`, `libm`, `proc-macro2`, `quote`, `serde_core`, `thiserror` and
`unicode-general-category`, in three separate target directories, with and without
`-C strip=symbols`, `strip = "symbols"` in the profiles and build-override settings. A hand-written
`fn main(){}` compiles and runs; a 2 MB stripped binary also ran, so the policy is not a blanket ban,
but every Cargo build script tried here was refused. WSL, Docker and MinGW are not installed, and
disabling Smart App Control needs the machine owner (Windows Security → App & browser control →
Smart App Control → Off; Microsoft documents that turning it back on requires reinstalling Windows).

Until this is lifted, `cargo build`, `cargo test`, `cargo clippy` and the offscreen screenshot example
(`cargo run -p soundcraft-ui-egui --example ui_shot -- out.png`) cannot run on this machine. Work that
depends on them is unverified — say so rather than implying a build passed.

**Options, in order of preference**

1. Turn Smart App Control off (owner action, one-way).
2. Build on another Windows machine, or in a Linux VM/WSL with the same commit.
3. Build the web target elsewhere and review it in a browser; it exercises the same UI crates.

### 2.2 Checks the project expects

For each crate you change: `cargo fmt`, `cargo clippy -p <crate> --all-targets`,
`cargo test -p <crate>`. Repository-wide when relevant: `cargo xtask assets`, `cargo xtask layers`,
`cargo xtask wasm`, `cargo xtask parity`. `cargo xtask ci` runs them together.

## 3. Conventions that will reject a change

- `#![deny(clippy::unwrap_used, expect_used, panic, unimplemented, todo, unreachable)]` at the top of
  the UI, model, engine and app crates; workspace lints also deny `wildcard_imports`,
  `cognitive_complexity`, `too_many_arguments` and `unsafe_code` outside the three plugin hosts.
- Panels change state through `engine.execute(id, params)`, never by mutating the session directly.
- Colours, sizes and fonts come from `theme::Tokens`.
- User-facing text goes through `crate::localization::text` / `localized_format!`; English is the key.
- Every asset needs a row in `ATTRIBUTION.md`; `cargo xtask assets` checks it.
- No GPL/LGPL/AGPL source, no third-party product artwork, no trademarked feature names.

## 4. Where SoundCraft work goes

| Concern | Path |
|---|---|
| Shell, screens, chrome, library, live | `crates/ui-egui/src/daw/` |
| Design tokens | `crates/ui-egui/src/theme.rs`, mirrored by `design/brand/tokens.css` |
| New user actions | `crates/engine/src/cmd/*` (with `specs()` registration and tests) |
| Show file | `crates/ui-egui/src/daw/showfile.rs` (serde + tests, no egui) |
| Device selection, multi-output | `crates/playback` (devices), `crates/model` (routing) |
| Drum kits, sample packs | new crates, no egui dependency |

## 5. Testing what cannot be seen

- Engine and model work: unit/property tests, `demo_engine()`, synthetic MIDI.
- UI work: `egui_kittest` harnesses (`crates/ui-egui/tests/it/`), synthetic input through the control
  channel, and `ui_shot` for offscreen renders.
- Live switching: synthetic transport, a two-song show fixture, assert the session actually changed
  and that a non-existent session path is reported.
- Physical MIDI/audio hardware can only be verified by hand; list those checks in `FEATURE_STATUS.md`
  instead of assuming them.

## 6. Git

The clone is `storytold/soundcraft` at `85623f2` (`v0.20.1`, main). Work on a branch; commit in
coherent milestones; never rewrite published history. This checkout has no remote credentials — do
not push from it.
