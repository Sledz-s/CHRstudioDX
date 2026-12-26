# Project architecture

The application is intentionally split into small modules. Most contributors only need to edit `src/user/` or add tests to an existing module.

| File | Responsibility |
|---|---|
| `src/main.rs` | Application entry point and native window options |
| `src/app.rs` | egui interface, tabs, document actions, editing tools and shortcuts |
| `src/document.rs` | Raw binary document loading, saving, resize and ZIP rejection |
| `src/formats.rs` | 8×8 planar format model, byte layouts, decode and pixel write |
| `src/nes.rs` | iNES / NES 2.0 header inspection and CHR-ROM range detection |
| `src/operations.rs` | Pixel transforms, flood fill and shape rasterization |
| `src/palettes.rs` | Built-in palette presets and RGB conversion helpers |
| `src/palette_io.rs` | `.chrpal`, JASC-PAL, NES RGB24 `.pal`, SNES BGR555 `.pal`, and raw RGB parsing/writing |
| `src/selection.rs` | Display grouping and selection geometry |
| `src/user/formats.rs` | Contributor-defined tile formats |
| `src/user/palettes.rs` | Contributor-defined palette presets |

## Data flow

1. `BinaryDocument` owns the original byte vector.
2. A `TileFormat` interprets byte ranges as 8×8 arrays of pixel IDs.
3. The editor converts selected tiles to a temporary contiguous pixel buffer for transforms and shape operations.
4. Edited pixel IDs are encoded back into the byte vector by `TileFormat::set_pixel`.
5. `UndoEntry` stores only the byte changes made by the operation.
6. Palette colors are only a display mapping from pixel IDs to RGB. The palette remap tool is different: it rewrites pixel IDs in the binary data.

## Palette colors versus pixel IDs

For a 2 BPP format, each pixel stores a value from 0 to 3. The palette bank decides which RGB color is displayed for each value. Changing a palette swatch does not change the stored pixel ID. Palette ID Remap rewrites those stored values, which is why it has a before/after comparison and participates in Undo/Redo.

## Adding features

- New planar byte layout: update `TileLayout` and `TileFormat::plane_byte_index`, then add byte-exact tests.
- New shape/edit operation: put pure pixel-buffer logic in `operations.rs`, test it there, and connect it to `app.rs` as a single undoable write.
- New palette file syntax: add parsing and serialization to `palette_io.rs` and tests; keep the GUI independent from its text syntax.
- Full imported RGB tables are stored separately from P1–P4 display banks. The source-color grid copies a chosen RGB value into the currently selected pixel-ID slot; it never changes the pixel ID in the document.
- New UI panels: prefer small methods in `app.rs` that call the pure core modules rather than embedding decoding logic in egui callbacks.
