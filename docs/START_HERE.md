# Start here: changing CHRstudioDX without getting lost

This page is the short map for people who want to customize CHRstudioDX. You usually do **not** need to edit the GUI.

## What should I edit?

| I want to… | Start here | Also read |
|---|---|---|
| Add a graphics format | `src/user/formats.rs` | [Adding formats](ADDING_FORMATS.md) |
| Add a built-in color palette | `src/user/palettes.rs` | [Adding palettes](ADDING_PALETTES.md) |
| Make a palette file for a user | Create a `.chrpal` file | [Palette files](PALETTE_FILES.md) |
| Add a new palette file importer | `src/palette_io.rs` | [Architecture](ARCHITECTURE.md) |
| Add a drawing operation | `src/operations.rs` | [Architecture](ARCHITECTURE.md) |
| Change menus, panels or shortcuts | `src/app.rs` | [Architecture](ARCHITECTURE.md) |

## The important idea: pixel IDs are not RGB colors

The graphics file stores small integer IDs. For example, in NES 2 BPP mode each pixel is ID `0`, `1`, `2` or `3`. The active palette bank decides which RGB color is shown for each ID.

- Editing an RGB swatch changes how an ID looks on screen. It does not change file bytes.
- **Palette ID Remap / Compare** changes the stored IDs. For example, `0x11 → 0x01` changes every source pixel with ID `0x11` to ID `0x01` in the selected tile region.
- The imported **Source color table** is a library of RGB swatches. Select a P1–P4 slot, then click a source swatch to assign its RGB color to that slot.

## Add a user format in three steps

1. Open `src/user/formats.rs`.
2. Add a `TileFormat::new("unique-key", "Visible name", BPP, TileLayout::...)` entry.
3. Run `cargo test`, then open a known binary sample and verify the first and last pixel of a tile.

The built-in layouts are `Sequential`, `Interleaved` and `Paired`. If your console uses a different bitplane order, read [Adding formats](ADDING_FORMATS.md) before extending `TileLayout`.

## Add a user palette in three steps

1. Open `src/user/palettes.rs`.
2. Add a `PaletteDefinition` with a unique lowercase `key`, a visible `name`, and one to four RGB banks.
3. Run `cargo test` and select that name in the Palette panel.

A color is written as `[red, green, blue]`, each channel from `0x00` to `0xFF`. One bank is repeated across P1–P4; multiple banks define them independently.

## Add your own palette without editing Rust

Use **Palette → Load palette…**. The easiest editable format is `.chrpal`:

```text
CHRSTUDIO-PAL 1
name=My Palette

[Bank 1]
#101018
#F0E8D8
#68A888
#D87068

[Bank 2]
#000000
#304080
#80A0D0
#FFF0D0
```

You can also import JASC-PAL, RGB24, common NES 64-color RGB `.pal` files and SNES 256-color BGR555 `.pal` files. Full source palettes appear below the four display banks. The `.dat` palette-set format used by YY-CHR is not imported yet.

## Before opening a pull request

Run these from the repository root:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Keep format decoders and pixel operations testable without egui. Add at least one test with a tiny byte array whose exact pixel IDs are known. Avoid putting hardware-specific decoding rules directly into `app.rs`.
