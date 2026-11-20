# DAW brand assets

All artwork here is original work drawn for this project. No Logic Pro, Apple, SoundCraft
or other product artwork, icon or typeface is copied or redistributed.

| File | Use | Notes |
|---|---|---|
| `daw-mark.svg` | Application mark, about window, installer icons | Three level bars on a rounded blue plate, identical to `assets/app-icon/icon.svg`: a level meter, not a musical quotation. |
| `tokens.css` | Design tokens shared by the prototype and the planned Rust theme | Colour, spacing, type scale, radii. |

Rules:

- The product name is **DAW**. Do not use Logic Pro, GarageBand, SoundCraft, Pro Tools,
  Ableton or FL Studio names in the interface, the installer, the window title or screenshots.
- The accent blue (`--accent`) is the only saturated colour used for *selection*; track colours are
  chosen by the user and never used to indicate state.
- Icons are drawn as strokes in code (`crates/ui-egui/src/icons.rs` in the application, inline SVG
  in the prototype) at a 1.5 px stroke at 16 px, so they stay legible at the interface densities
  the settings offer.
- Typefaces: the application uses the fonts already bundled with the repository (see
  `crates/ui-egui/src/fonts.rs`). The prototype uses the system UI font stack. No Apple font file
  is embedded or shipped.
