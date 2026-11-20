# DAW interface prototype

**This is a design prototype, not the application.** It is a single self-contained HTML file used to
agree the visual language, layout and interaction model before the same screens are written in the
Rust UI. It makes no sound, opens no projects and has no engine behind it.

Open `index.html` in a browser (no server or build needed).

## What it demonstrates

- **Home** — wordmark, new/open, recent projects, Studio/Live/Library/Instruments/Settings, startup
  behaviour, theme, accent colour and density.
- **Studio** — Logic-shaped transport bar (position, tempo, signature, key, time, transport, cycle,
  click, count-in), inspector with Library / Inspector / Pads tabs, track headers with instrument
  icons and M/S/R, coloured regions on a bar ruler, piano roll with a keyboard and scale notes.
- **Floating Mixer** — a window that drags, resizes, shows per-strip inserts, sends, pan, fader, stereo
  meters, dB readout and name plate; opened from the Mixer button or ⌘2 in the real app.
- **Live** — large current-song display, tempo, previous/next, song list with per-song kit and
  instrument, sound-check routing badge, device list, performance notes.
- **Theme** — dark/light, four accent colours and two densities, all through tokens.

Screenshots: `studio.png`, `home.png`, `live.png`.

## What it deliberately does not do

- No audio engine, no MIDI, no file access, no persistence.
- Numbers (CPU, latency, pack sizes) are placeholders.
- It does not encode engine behaviour; `ARCHITECTURE.md` is the source of truth for that.

## Mapping to the application

| Prototype region | Rust module (planned) | Existing code it drives |
|---|---|---|
| Transport bar | `crates/ui-egui/src/daw/chrome.rs` | `transport.*`, `event.tempo`, `options.*`, `session.format_position` |
| Home | `daw/home.rs` | `session.new/open`, recents, preferences |
| Library | `daw/library.rs` | background import, `file.import_*` |
| Floating Mixer | `daw/mod.rs` | `mix_window::content` unchanged |
| Live | `daw/live.rs`, `daw/showfile.rs` | `session.open`, `event.tempo`, `mix.mute/solo`, `mix.volume` |
| Tokens | `crates/ui-egui/src/theme.rs` | `Tokens::DARK` / `Tokens::LIGHT` |

Tokens live in `../brand/tokens.css`; the prototype inlines them only so it stays one file that can be
opened from disk.
