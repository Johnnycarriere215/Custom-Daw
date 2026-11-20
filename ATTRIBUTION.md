# Attribution

Every asset bundled with or committed to SoundCraft is listed here with its author, source and
license. `cargo xtask assets` fails CI when a tracked asset file has no row.

**Rule:** no Avid, Pro Tools, Adobe or other proprietary icons, images, sounds or presets — ever.
Assets must be original, public domain (CC0) or permissively licensed. See `AGENTS.md`.

## Icons

All UI icons (tools, transport, track buttons) are drawn procedurally in
`crates/ui-egui/src/icons.rs` by the SoundCraft contributors (MIT OR Apache-2.0). No UI icon image
files are used. The app icon (`assets/app-icon/`, three level bars on a blue plate, drawn as
original SVG by the SoundCraft contributors) is listed under Files below.

## Audio

The demo session's audio (drums, bass, pad) and its MIDI parts are synthesised in code in
`crates/engine/src/demo.rs` by the SoundCraft contributors (MIT OR Apache-2.0). No sample files
are bundled.

## Fonts

SoundCraft bundles no font files. It uses the default fonts shipped inside the `egui` crate
(Ubuntu-Light: Ubuntu Font Licence 1.0; Hack: MIT; Noto Emoji: OFL-1.1; emoji-icon-font: MIT)
and, at runtime, the operating system's own UI fonts when available (never redistributed).

## Bundled egui font icons

These dependency fonts are embedded by the pinned egui font definitions; no font file is added
here. The subset uses default_fonts; the parent face uses monochrome_emoji_fonts.

| Asset | Author | Source | Licence |
|---|---|---|---|
| `epaint_default_fonts/fonts/egui-icons.ttf` | John Slegers (emoji-icon-font) | https://github.com/storytold/egui/blob/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts/egui-icons.txt; original https://github.com/jslegers/emoji-icon-font | MIT (complete copyright and permission text in NOTICE) |
| `epaint_default_fonts/fonts/emoji-icon-font.ttf` | John Slegers | https://github.com/storytold/egui/blob/6d518fc799681571963842f95b55a6b68431b15a/crates/epaint_default_fonts/fonts/emoji-icon-font-mit-license.txt; original https://github.com/jslegers/emoji-icon-font | MIT (complete copyright and permission text in NOTICE) |

## Files

| Path | Author | Source | License |
|---|---|---|---|
| `docs/brand/artcraft-logo.svg` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms (`docs/brand/LICENSE-brand.txt`) |
| `docs/brand/artcraft-logo.png` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `docs/brand/artcraft-logo-white.svg` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `docs/brand/artcraft-logo-white.png` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `docs/brand/artcraft-mark.svg` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `docs/brand/artcraft-mark.png` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `docs/brand/artcraft-mark-black.svg` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `docs/brand/artcraft-mark-black.png` | ArtCraft Team | ArtCraft brand assets | ArtCraft brand terms |
| `assets/app-icon/icon.svg` | SoundCraft contributors | original (three level bars on a rounded blue plate; placeholder app icon) | MIT OR Apache-2.0 |
| `packaging/macos/dmg/` (all files) | @XusBadia | original (macOS DMG window background and layout, from the app icon; see `packaging/macos/dmg/README.md`) | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-1024.png` | SoundCraft contributors | original, rendered from `icon.svg` | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft-macos-512.png` | SoundCraft contributors | original, rendered from `icon.svg` | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft.icns` | SoundCraft contributors | original, rendered from `icon.svg` | MIT OR Apache-2.0 |
| `assets/app-icon/soundcraft.ico` | SoundCraft contributors | original, rendered from `icon.svg` | MIT OR Apache-2.0 |
| `assets/app-icon/hicolor/` | SoundCraft contributors | original, rendered from `icon.svg` (16–512 px PNGs and the scalable SVG) | MIT OR Apache-2.0 |
| `docs/images/` | SoundCraft contributors | screenshots of SoundCraft rendered from the synthesised demo session | MIT OR Apache-2.0 |

## DAW project additions

Files added by the DAW interface work in this repository. Their author is this project; they are
original work released under the repository's own licence.

| Path | Author | Source | License |
|---|---|---|---|
| `design/brand/daw-mark.svg` | DAW project | original (five rounded bars on a plate) | MIT OR Apache-2.0 |
| `design/brand/tokens.css` | DAW project | original | MIT OR Apache-2.0 |
| `design/prototype/index.html` | DAW project | original | MIT OR Apache-2.0 |
| `design/prototype/home.png`, `studio.png`, `live.png` | DAW project | screenshots of `design/prototype/index.html` | MIT OR Apache-2.0 |
| `scripts/install-macos.sh`, `scripts/install-local.sh` | DAW project | original | MIT OR Apache-2.0 |

The DAW name and mark are original to this project. No Apple, Logic Pro, Avid, Pro Tools, Ableton or
Image-Line trademark, logo, icon or artwork is used or redistributed. No font file was added.

## Visual research

- Apple's Logic Pro user guide (<https://support.apple.com/guide/logicpro/welcome/mac>) was studied
  for the structure of the workspace: control bar, Tracks area, Inspector, Library, Mixer, Smart
  Controls and the editors.
- Three screenshots of Logic Pro supplied by the project owner were used as the primary visual
  reference for proportions, panel organisation and colour balance.
- The interface reproduces layout conventions, not proprietary graphics: no screenshot, icon, font or
  artwork from another product is copied into this repository or the application.

## Content policy for instruments and samples (planned)

Every bundled or downloadable audio file needs a row in this file with its creator, source, licence
and attribution requirement. CC0 and public-domain material is preferred; "publicly downloadable" is
never treated as a redistribution licence. The planned Tabla collection uses only recordings whose
licence permits redistribution, with stroke names verified against published references. The
"TOOL-inspired" material is limited to original presets, effect chains and sound-design notes; no
commercial recording is sampled, isolated or bundled.
