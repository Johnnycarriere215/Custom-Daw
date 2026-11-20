# DAW app icon

**Three level bars on a blue plate**: the same mark the application draws in its own DAW bar and
on its Home screen, so the icon, the window and the interface are one logo. Nothing is lettering,
so it reads at 16 px as well as at 1024 px.

This is still original placeholder artwork: there is nothing to replace from upstream, and
`packaging/icons.sh` regenerates every file from `icon.svg`.

## Palette

| Colour | Hex | Used for |
|---|---|---|
| Plate top | `#4c8fe8` | Top of the plate gradient |
| Plate bottom | `#2e6bc2` | Bottom of the plate gradient |
| Bar | `#ffffff` | The three bars |

## Geometry

A 512 × 512 viewBox, a rounded square plate with `rx=112`. Three bars of width 51.2 (10% of the
tile) and heights 36%, 62% and 46% of the tile, centred at 28%, 50% and 72% across. Windows and
Linux use the full tile. The macOS icons (`soundcraft.icns`, `soundcraft-macos-512.png`) sit on
Apple's grid: an 824/1024 body with a transparent margin (a 62.136 unit inset in this viewBox).

## Provenance and licence

Drawn from scratch as hand-placed SVG paths by the SoundCraft contributors; no source image was
traced or copied. MIT OR Apache-2.0, like the code (see `ATTRIBUTION.md`).

## Files

| File | What it is |
|---|---|
| `icon.svg` | The canonical vector |
| `soundcraft-1024.png` | 1024 px render |
| `soundcraft-macos-512.png` | Runtime window/Dock icon on macOS (Apple grid margin) |
| `soundcraft.icns` | macOS bundle icon |
| `soundcraft.ico` | Windows icon (16–256 px), embedded in `soundcraft.exe` and used by the MSI |
| `hicolor/<size>x<size>/apps/ai.storyteller.soundcraft.png` | Linux/FreeBSD icon theme, 16–512 px, plus `scalable/` |

Regenerate everything with `packaging/icons.sh` (needs `resvg`, and `iconutil` on macOS for the
`.icns`). This revision was rendered without those tools: the SVG's own geometry was drawn with
supersampling in Pillow, `cargo xtask ico` packed the `.ico`, and the `.icns` was written as PNG
entries directly. Re-running `icons.sh` on a machine with `resvg` reproduces the same artwork.

`packaging/macos/dmg/` still bakes the previous icon into the disk-image background; regenerate
that background (it needs `resvg` too) the next time the DMG layout changes.
