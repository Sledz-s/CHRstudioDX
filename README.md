# CHRstudioDX

> **WARNING!!!!**
>
> Whole program was made by AI!
>
> Program is open-source for everyone  
> It was make because I need a replacement for YYCHR but for linux  
> Do whatever you want with code

CHRstudioDX is a portable tile graphics and binary editor for retro-console graphics. It started as a YY-CHR replacement for Linux and is written in Rust with `eframe` / `egui`.

The project is intentionally open and hackable. The goal is to make the code approachable for people who want to add console formats, palette presets, importers, drawing tools or other features without having to understand the entire GUI first.

**Current Rust version: 1.0.0**

---

## Contents

1. [Features](#features)
2. [Build and run](#build-and-run)
3. [Interface and shortcuts](#interface-and-shortcuts)
4. [Working with NES ROM and CHR-ROM](#working-with-nes-rom-and-chr-rom)
5. [Graphics formats](#graphics-formats)
6. [Palette workflow](#palette-workflow)
7. [Palette file formats](#palette-file-formats)
8. [Adding a graphics format](#adding-a-graphics-format)
9. [Adding a built-in palette](#adding-a-built-in-palette)
10. [Project structure and architecture](#project-structure-and-architecture)
11. [Contributing and code guidelines](#contributing-and-code-guidelines)
12. [Publishing on GitHub](#publishing-on-github)
13. [Testing](#testing)
14. [Known limitations](#known-limitations)
15. [Release notes](#release-notes)
16. [Localization and adding another language](#localization-and-adding-another-language)
17. [License](#license)

---

## Features

- Open raw binary files regardless of their extension. ZIP archives are deliberately rejected.
- Start with a blank 8 KiB CHR-RAM workspace. The untouched initial `Untitled` placeholder is replaced when the first real file or new document is opened/created; if edited, it stays as a normal tab.
- Detect iNES and NES 2.0 headers, including optional 512-byte trainers.
- Switch the display between the **whole ROM/file** and the **CHR-ROM data region**. Both views edit the same original file buffer; saving preserves the complete ROM.
- Decode 1 BPP, NES 2 BPP, Game Boy 2 BPP and SNES 2/4/8 BPP planar tiles.
- Read-only tileset preview on the left and a pixel editor viewport on the right.
- Select and edit groups from 1×1 to 4×4 tiles; drag the selection one tile at a time.
- Display groups as 8×8, 8×16 or 16×16.
- Multiple document tabs with per-document format, source view, offset, selection, zoom, clipboard and undo history.
- Pencil, fill, line, rectangle and ellipse tools.
- Cut, copy, paste, rotate, undo and redo.
- Load user palettes from `.chrpal`, JASC-PAL, raw RGB24, common NES `.pal` (64 RGB colors) and SNES `.pal` (256 BGR555 colors); save the active palette as `.chrpal`.
- Show a full imported source-color table; click a source swatch to assign its RGB value to the currently selected pixel-ID slot.
- Palette ID remap with original and modified previews.
- Add source-level custom formats and palette presets in `src/user/`.
- English and Polish UI, including built-in format names, display modes, palette preset labels and palette import errors; extra `.lang` files add more languages without changing Rust code.
- The entire project documentation is kept in this single `README.md`.
- Export a decoded tileset to PNG.

## Build and run

### Requirements

- Rust stable with Cargo. `eframe 0.38.1` requires Rust 1.95 or newer.
- Linux: a C/C++ toolchain, `pkg-config`, X11/Wayland and OpenGL development libraries.
- Windows: Rust via rustup and the platform build tools required by eframe.
- macOS: Xcode command-line tools and Rust via rustup.

### Linux (Ubuntu / Linux Mint / derivatives)

```bash
sudo apt update
sudo apt install build-essential pkg-config \
  libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

Install or update Rust with [rustup](https://rustup.rs/):

```bash
rustup update stable
```

Build and run from the directory containing `Cargo.toml`:

```bash
cargo test
cargo run --release
```

The first Cargo run downloads dependencies. `run_linux.sh` is also provided. On Windows, run `run_windows.bat` or use the Cargo commands from PowerShell.

The application starts in the operating-system language when it is Polish; otherwise it starts in English. You can switch at any time using **Language** in the menu bar. Your choice is saved between launches.

---

## Interface and shortcuts

### Main layout

- **Left panel:** read-only tileset overview. Drag here to move the selected tile group.
- **Right panel:** editable pixel viewport.
- **Palette panel:** compact, touching color swatches, four display banks and the imported source-color table.
- **Document tabs:** multiple files can remain open at once. Each tab keeps its own data view, format, offset, selection, zoom, clipboard and Undo/Redo history.

### Keyboard and mouse controls

| Action | Shortcut / input |
|---|---|
| Paint with active color | Left mouse button |
| Paint color ID 0 | Right mouse button |
| Sample a pixel | Ctrl + left mouse button |
| Pencil / Fill / Line / Rectangle / Ellipse | `B` / `G` / `L` / `U` / `E` |
| Select tile group size | Ctrl + mouse wheel over a tile view |
| Move selection | Drag with the left mouse button in the left preview |
| Zoom editor | Ctrl + `+` / Ctrl + `-` / Ctrl + `0` |
| Choose color ID 0–3 | `1` / `2` / `3` / `4` |
| Choose palette bank P1–P4 | Alt + `1` / `2` / `3` / `4` |
| Cut / Copy / Paste | Ctrl + `X` / `C` / `V` |
| Undo / Redo | Ctrl + `Z` / Ctrl + `Y` (or Ctrl + Shift + `Z`) |
| Rotate 90° clockwise / counterclockwise | Ctrl + `R` / Ctrl + Shift + `R` |
| Next / previous tab | Ctrl + Tab / Ctrl + Shift + Tab |
| Close tab | Ctrl + `W` |
| Move data offset | Alt + arrow keys |

Cut, Copy and Paste use the editor's internal pixel clipboard. They work on the selected rectangular tile area. They do not read or write arbitrary text from the operating-system clipboard.

---

## Working with NES ROM and CHR-ROM

When an iNES or NES 2.0 ROM is opened, CHRstudioDX inspects its 16-byte header and detects the PRG and CHR data ranges. If a valid CHR-ROM range exists, the program opens the file in **CHR-ROM** view by default.

The toolbar contains a **Source** selector:

- **ROM** shows the entire file as one continuous binary region. This includes the iNES header, optional trainer, PRG-ROM and CHR-ROM bytes.
- **CHR-ROM** shows only the CHR-ROM bytes described by the header.

The selector is also available in **View → Show whole ROM / file** and **View → Show CHR-ROM only**.

### Important: the file is never split into separate documents

CHRstudioDX always keeps the complete original ROM in one `BinaryDocument`. CHR-ROM mode is only a restricted display/editing range over that byte vector.

- Painting while **CHR-ROM** is selected writes to the correct absolute byte offsets inside the original `.nes` file.
- Saving writes the complete original ROM file, not a CHR-only fragment.
- The header, trainer and PRG-ROM bytes are left untouched unless you deliberately switch to **ROM** view and edit those bytes.
- Offset values are absolute offsets from the beginning of the file. The CHR-ROM view starts at the computed absolute CHR offset.
- The active data view is stored separately for each tab.

If a ROM declares **CHR-RAM** (CHR size is zero), the file does not contain graphics bytes for that RAM. The CHR-ROM selector is disabled. Use the default 8 KiB blank workspace or open a separate CHR binary file to work on CHR-RAM graphics.

If a ROM has a malformed or incomplete CHR-ROM range, only the whole-file view is available. The program does not invent or guess missing CHR data.

**Safety note:** resizing a complete NES ROM does not automatically update its iNES / NES 2.0 header. The file can therefore become inconsistent with its declared PRG/CHR sizes after resizing. For normal graphics editing, avoid resizing the ROM itself.

---

## Graphics formats

A base tile is always 8×8 pixels. The format defines how its bitplanes are arranged in the file. The 8×16 and 16×16 options are display/selection groupings; they do not change the underlying console tile encoding.

| Format | BPP | Bytes per 8×8 tile | Layout |
|---|---:|---:|---|
| 1-bit | 1 | 8 | Sequential |
| Nintendo NES | 2 | 16 | Sequential bitplanes |
| Game Boy | 2 | 16 | Interleaved scanline planes |
| SNES | 2 | 16 | Paired planes |
| SNES | 4 | 32 | Paired planes |
| SNES | 8 | 64 | Paired planes |
| Custom planar | 1–8 | 8 × BPP | User-selected supported layout |

### Built-in byte layouts

| `TileLayout` | Meaning | Example |
|---|---|---|
| `Sequential` | One complete 8-byte bitplane after another | NES 2 BPP |
| `Interleaved` | Plane bytes are adjacent for each scanline | Game Boy 2 BPP |
| `Paired` | Bitplanes are stored in adjacent 16-byte pairs | SNES 2/4/8 BPP |

Each bitplane contributes one bit to every pixel. 2 BPP produces pixel IDs 0–3, 4 BPP produces IDs 0–15, and 8 BPP produces IDs 0–255.

NES 2 BPP stores plane 0 in bytes 0–7 and plane 1 in bytes 8–15. NES pixels are read most-significant-bit first within each row byte.

---

## Palette workflow

CHRstudioDX keeps **pixel IDs** separate from their displayed **RGB colors**.

For example, in NES 2 BPP each pixel stores an ID from `0` to `3`. The active palette bank decides which RGB color is displayed for each ID.

- Changing an RGB swatch changes the display color for an ID. It does not alter the graphics bytes.
- The imported **Source color table** is a reusable library of RGB swatches. Select a slot in P1–P4, then click a source swatch to assign its RGB value to that slot.
- **Palette ID Remap / Compare** changes the stored pixel IDs. For example, `0x11 → 0x01` rewrites every selected pixel whose ID is `0x11` to `0x01`. The left preview shows the original selection and the right preview shows the mapped result. Applying the remap writes the new IDs into the document and is undoable.

Palette ID remapping edits pixel values in the selected tile block. It is not a nametable attribute editor and does not assign per-screen NES subpalettes.

### Load and save palettes

Use **Palette → Load palette…** or the **Load…** button in the palette panel. Use **Palette → Save palette as…** to save the four active banks as `.chrpal`.

---

## Palette file formats

### Native `.chrpal` format

`.chrpal` is a UTF-8 text file. It supports a name and up to four color banks. Each color is written as `#RRGGBB` or as three decimal RGB values.

```text
CHRSTUDIO-PAL 1
name=Example NES Palette

[Bank 1]
#0F0F0F
#FCFCFC
#00A800
#F83800

[Bank 2]
#101820
#F0E8D0
#80B8A0
#E08070
```

Rules:

- The first line is `CHRSTUDIO-PAL 1`.
- `name=` is optional. When omitted, the filename becomes the palette name.
- Bank sections are `[Bank 1]` through `[Bank 4]`.
- Each bank must contain 1–256 colors.
- A color can be `#RRGGBB`, `0xRRGGBB`, `RRGGBB`, or three decimal values such as `255 128 64`.
- Lines beginning with `;` or `//` are comments. An inline semicolon starts a comment.
- If only one bank is supplied, the editor copies it to all four UI banks.
- If fewer colors are supplied than the active graphics format needs, remaining entries use grayscale fallback values.

### JASC-PAL

The importer accepts JASC-PAL version `0100`:

```text
JASC-PAL
0100
4
15 15 15
252 252 252
0 168 0
248 56 0
```

The count line is followed by that many decimal RGB triplets. The loaded palette is copied to all four UI banks.

### NES `.pal` (64 × RGB24)

A common NES emulator palette file is 192 bytes: 64 colors, each stored as three bytes in `R, G, B` order. CHRstudioDX reads this as a 64-color source table. In NES 2 BPP mode, a tile still stores only four pixel IDs; the 64-color source table is a color library, not 64 IDs addressable by one tile.

### SNES / YY-CHR `.pal` (256 × BGR555)

A 512-byte file is read as 256 little-endian 15-bit SNES colors. Each color is a 16-bit word:

- bits 0–4: red (5 bits)
- bits 5–9: green (5 bits)
- bits 10–14: blue (5 bits)
- bit 15: unused

The importer expands each 5-bit channel to 8-bit RGB.

### Raw RGB triplets

A binary palette can also be loaded when it contains consecutive RGB bytes:

```text
R G B  R G B  R G B ...
```

The file length must be divisible by 3 and contain no more than 256 colors. This is a simple RGB triplet format, not a universal interpretation of every `.pal` file. The importer recognizes 192-byte NES RGB tables and 512-byte SNES BGR555 tables before applying the generic RGB24 rule.

### Source color table

When a loaded palette contains more colors than the current tile format can address (for example 64 NES hardware colors while editing 2 BPP tiles), the palette panel displays a separate source-color grid:

1. Click a color slot in P1, P2, P3 or P4. This chooses the pixel ID whose display color you want to change.
2. Click a color in **Source color table**.
3. The selected display slot receives that RGB value. The source table remains unchanged so you can reuse its colors.

This works like a small color library. It does not rewrite the pixel IDs in the binary graphics file.

### YY-CHR `.dat` palette sets

YY-CHR `.dat` palette-set files are separate from RGB `.pal` files. They contain indexed palette-set information rather than a universal list of RGB triplets. CHRstudioDX does **not** import `.dat` files yet. Do not load a `.dat` file as RGB data; convert the desired color banks into `.chrpal` for now.

A sample native palette is available at `examples/palettes/nes-demo.chrpal`.

---

## Adding a graphics format

For ordinary formats, edit only `src/user/formats.rs`. The Format selector reads the `FORMATS` array automatically. No GUI changes are required when one of the existing layouts matches the console format.

### 1. Choose a byte layout

| Layout | Byte arrangement | Example |
|---|---|---|
| `TileLayout::Sequential` | Each plane occupies a complete 8-byte block | NES |
| `TileLayout::Interleaved` | Plane bytes are adjacent for each scanline | Game Boy |
| `TileLayout::Paired` | Planes are stored in adjacent 16-byte pairs | SNES |

### 2. Add a registry entry

Open `src/user/formats.rs` and add a `TileFormat::new(...)` entry:

```rust
use crate::formats::{TileFormat, TileLayout};

pub const FORMATS: &[TileFormat] = &[
    TileFormat::new(
        "my-console-2bpp",       // unique key; lowercase and hyphens are recommended
        "My Console / 2 BPP",    // label shown in the UI
        2,                        // bits per pixel / number of bitplanes
        TileLayout::Sequential,   // byte layout
    ),
];
```

Field meanings:

- `key`: stable internal identifier. Keep it unique across built-in and custom formats.
- `name`: human-readable label displayed in the UI.
- `bpp`: number of bitplanes, from 1 to 8.
- `layout`: one of the supported byte layouts.

Tile byte size is `8 * bpp`. Pixel color count is `1 << bpp`.

### 3. Test the format

Add tests in `src/formats.rs` or beside the new implementation. A good test should:

1. Set one known bit in each bitplane.
2. Decode the tile and check the exact pixel ID and x/y coordinate.
3. Call `set_pixel` and verify the resulting bytes.
4. Check the first and last pixel in a scanline to catch MSB/LSB ordering mistakes.

Run:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

### 4. When the three layouts are not enough

Do not force an incompatible format into the wrong layout. Add a new `TileLayout` variant in `src/formats.rs`, then update `TileFormat::plane_byte_index` with the byte offset for every `(plane, y)` pair. Add decode and encode tests before registering it in `src/user/formats.rs`.

The current editor expects each tile to be independently addressable and to contain exactly 8×8 pixels. Compressed tiles, swizzled tile groups, delta encoding or game-specific compression need a separate decoder/encoder layer; they are not represented by `TileLayout` alone.

---

## Adding a built-in palette

Built-in palette presets live in `src/user/palettes.rs`. This is the recommended place for palettes you want to contribute to the repository.

### Palette definition

```rust
use crate::palettes::PaletteDefinition;

pub const PALETTES: &[PaletteDefinition] = &[
    PaletteDefinition {
        key: "my-palette",       // unique identifier
        name: "My Palette",      // name shown in the UI
        banks: &[
            &[
                [0x10, 0x10, 0x18], // ID 00: red, green, blue
                [0xF0, 0xE8, 0xD8], // ID 01
                [0x68, 0xA8, 0x88], // ID 02
                [0xD8, 0x70, 0x68], // ID 03
            ],
            &[
                [0x00, 0x00, 0x00],
                [0x30, 0x40, 0x80],
                [0x80, 0xA0, 0xD0],
                [0xFF, 0xF0, 0xD0],
            ],
        ],
    },
];
```

`banks` accepts one to four color arrays:

- One array: the editor repeats that bank for P1, P2, P3 and P4.
- Two to four arrays: each array supplies P1, P2, P3 and P4 in order. Missing banks repeat the first bank.
- Each color is `[red, green, blue]` with values from `0x00` to `0xFF`.
- The active graphics format controls how many entries are used. Short banks are extended with grayscale fallback colors; entries beyond the format's color count remain stored but are not shown in that mode.

The Palette selector discovers this array automatically. No UI changes are needed.

Use a unique lowercase `key` with hyphens and a short, clear `name`. Avoid reusing built-in preset names.

Users do not need to modify Rust source to use their own palettes. They can choose **Palette → Load palette…** and load `.chrpal`, JASC-PAL or supported binary RGB palette files.

---

## Project structure and architecture

| File | Responsibility |
|---|---|
| `src/main.rs` | Application entry point and native window options |
| `src/i18n.rs` | Locale loading, fallback lookup, language selection and preference persistence |
| `locales/en.lang` | Built-in English UI strings |
| `locales/pl.lang` | Built-in Polish UI strings |
| `src/app.rs` | egui interface, tabs, document actions, data-source view, tools and shortcuts |
| `src/document.rs` | Raw binary document loading, saving, resize and ZIP rejection |
| `src/formats.rs` | 8×8 planar format model, byte layouts, decode and pixel write |
| `src/nes.rs` | iNES / NES 2.0 header inspection and CHR-ROM range detection |
| `src/operations.rs` | Pixel transforms, flood fill and shape rasterization |
| `src/palettes.rs` | Built-in palette presets and RGB conversion helpers |
| `src/palette_io.rs` | `.chrpal`, JASC-PAL, NES RGB24 `.pal`, SNES BGR555 `.pal`, and raw RGB parsing/writing |
| `src/selection.rs` | Display grouping and selection geometry |
| `src/user/formats.rs` | Contributor-defined tile formats |
| `src/user/palettes.rs` | Contributor-defined palette presets |

### Data flow

1. `BinaryDocument` owns the complete original byte vector.
2. A `TileFormat` interprets byte ranges as 8×8 arrays of pixel IDs.
3. `DataView` chooses which absolute byte range is currently displayed: the complete file or the detected CHR-ROM region.
4. The editor converts selected tiles to a temporary contiguous pixel buffer for transforms and shape operations.
5. Edited pixel IDs are encoded back into the original byte vector by `TileFormat::set_pixel`.
6. `UndoEntry` stores only the byte changes made by the operation.
7. Palette colors are a display mapping from pixel IDs to RGB. Palette ID Remap is different: it rewrites pixel IDs in the document.

### Palette colors versus pixel IDs

For a 2 BPP format, each pixel stores a number from 0 to 3. The active palette bank decides which RGB value is displayed for each number. Changing an RGB swatch does not change file bytes. Palette ID Remap changes the stored numbers, which is why it has a before/after comparison and participates in Undo/Redo.

### Where to add features

- New planar byte layout: update `TileLayout` and `TileFormat::plane_byte_index`, then add byte-exact tests.
- New shape/edit operation: put pure pixel-buffer logic in `operations.rs`, test it there, and connect it to `app.rs` as a single undoable write.
- New palette file syntax: add parsing and serialization to `palette_io.rs` and tests; keep the GUI independent from its text syntax.
- Full imported RGB tables are stored separately from P1–P4 display banks. The source-color grid copies a chosen RGB value into the currently selected pixel-ID slot; it never changes the pixel ID in the document.
- New UI panels: prefer small methods in `app.rs` that call the pure core modules rather than embedding decoding logic in egui callbacks.

Most contributors should start with `src/user/formats.rs` or `src/user/palettes.rs`. Only add or edit GUI code when a new feature genuinely requires it.

---

## Localization and adding another language

The interface uses small UTF-8 `.lang` files. English and Polish are bundled in the source tree:

```text
locales/
├── en.lang
└── pl.lang
```

The language menu is built automatically from the locale files. The selected language is saved in the user's application settings and restored on the next launch. Both built-in translations use the same set of keys, and a unit test checks that they remain in sync. If a translation key is missing in an added language, CHRstudioDX falls back to the English value; if that is also missing, it displays the key itself so omissions are easy to spot.

### Add a language without changing Rust code

1. Copy `locales/en.lang` to a new file, for example `locales/de.lang`.
2. Change the metadata at the top:

   ```ini
   code=de
   name=Deutsch
   ```

3. Translate the values on the right side of `=`. **Do not change the keys on the left.**
4. Save the file as UTF-8.
5. Restart CHRstudioDX. `Deutsch` will appear in the **Language** menu automatically.

New locale files are discovered from the project's `locales/` directory (when running with the project as the working directory) and from a `locales/` directory beside the application executable. For a packaged build, ship the `locales/` folder beside the binary so users can add or edit translations without rebuilding the application. English and Polish remain embedded fallbacks.

### Translation file syntax

```ini
# Comments start with #
code=de
name=Deutsch
menu.file=Datei
file.open=Öffnen…  (Ctrl+O)
status.copy={width}×{height} Kacheln in die CHR-Zwischenablage kopiert.
```

- One `key=value` pair per line.
- Keys are stable identifiers such as `menu.file` or `status.copy`.
- Keep placeholders such as `{path}`, `{count}`, `{width}` and `{height}` exactly as written. The app replaces them at runtime.
- Escape a literal newline as `\n`, a backslash as `\\`, or an equals sign in a value as `\=`.
- UTF-8 characters are supported, including Polish letters, German umlauts and other scripts supported by the selected font.
- Missing keys automatically fall back to English.

When adding a new UI string in Rust, use `self.tr("some.category.key")` for fixed text or `self.trf("some.category.key", &[("name", value)])` for text with placeholders. Add the same key to both built-in `locales/en.lang` and `locales/pl.lang`, then add it to any other locale files. Keep keys identical across all language files; `cargo test` checks that the two bundled dictionaries have matching keys and matching `{placeholder}` names. Avoid hard-coding user-facing strings directly in widgets. Built-in format and palette names are displayed through translation keys, while user-defined format names and imported palette names remain as supplied by the user.

### Change the default language

Users can select **Language → Polski** or **Language → English** in the menu. The selection is persisted automatically. On a fresh configuration, the app detects Polish from `LC_ALL`, `LC_MESSAGES` or `LANG`; otherwise it starts in English.

---

## Contributing and code guidelines

Contributions are welcome. The project is AI-assisted and intentionally open for people to inspect, change and redistribute under the MIT license.

Good first contributions:

- Add a tested format in `src/user/formats.rs`.
- Add a palette preset in `src/user/palettes.rs`.
- Add a palette parser with a small fixture and unit tests.
- Improve tooltips, keyboard shortcuts or editor usability.
- Report incorrect tile layouts with a minimal binary sample and the expected pixel IDs.

Before opening a pull request, run:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Code guidelines:

- Keep format decoding, file parsing and pixel operations independent of the GUI.
- Prefer simple functions with explicit inputs and outputs.
- Document public structs, enum variants and non-obvious byte layouts.
- Keep each edit operation undoable as one transaction.
- Do not silently reinterpret unknown or unsupported file formats.
- Do not commit ROMs, copyrighted game assets, build output or personal files.

For bug reports, include your OS, Rust version (`rustc --version`), the command you ran, the complete error output and a small reproducible example where possible. Do not upload commercial ROMs or copyrighted game graphics unless you have permission to share them.

If you modify a decoder, include a test that checks exact pixel IDs and exact encoded bytes. Visual screenshots are useful, but they do not replace byte-level tests.

---

## Publishing on GitHub

The repository includes a README, MIT license, `.gitignore` and GitHub Actions workflow. The project documentation is intentionally kept in this one README.

### 1. Create an empty repository

On GitHub, create an empty repository named `CHRstudioDX` (or choose another name). Do not ask GitHub to create an extra README, `.gitignore` or license because those files already exist in this folder.

### 2. Push the project

Run these commands from the directory containing `Cargo.toml`:

```bash
git init
git add .
git status
git commit -m "Initial CHRstudioDX release"
git branch -M main
git remote add origin https://github.com/YOUR_GITHUB_NAME/CHRstudioDX.git
git push -u origin main
```

Replace `YOUR_GITHUB_NAME` with your GitHub username and change the repository name if needed.

Before committing, read `git status`. The `.gitignore` excludes build output and common ROM/graphics files, but still check that you are not committing copyrighted game assets, private files or ROM dumps.

### 3. Generate and commit Cargo.lock

CHRstudioDX is an application, so keeping `Cargo.lock` in the repository makes dependency resolution reproducible. Cargo creates it the first time you run:

```bash
cargo test
```

After that command, commit the generated lockfile:

```bash
git add Cargo.lock
git commit -m "Add Cargo lockfile"
git push
```

Do not hand-write `Cargo.lock`.

### 4. Check GitHub Actions

The workflow at `.github/workflows/ci.yml` runs `cargo test` and `cargo build --release` on Linux, Windows and macOS after each push and pull request. Open the repository's **Actions** tab on GitHub to see its result.

### 5. Create a release

When a version is ready, create a tag and push it. For this release:

```bash
git tag v1.0.1
git push origin v1.0.1
```

A tag marks the source revision. It does not automatically create downloadable compiled binaries; attach binaries to a GitHub Release separately after building the application for each operating system.

---

## Testing

Run all unit tests:

```bash
cargo test
```

Before publishing, also run:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Unit tests cover tile decoding/encoding, iNES header parsing, CHR-ROM range calculation, selection geometry, pixel operations and palette-file parsing/round-tripping.

---

## Known limitations

- CHR-ROM extraction is based on iNES / NES 2.0 header sizes and the trainer flag. The editor does not emulate cartridge mappers or resolve game-specific banks dynamically.
- A CHR-RAM game does not store its graphics in the ROM file. The CHR-ROM source selector is therefore unavailable for such a file.
- Game Boy and SNES ROM graphics are viewed as raw bytes. Their location and compression are game-specific, so the user must select the offset. The application does not decompress game-specific assets.
- Compressed tile sets, swizzled tile groups, delta encoding and custom game asset formats need their own decoder/encoder implementation.
- YY-CHR `.dat` palette-set import is not implemented yet.
- Resizing a complete NES ROM does not automatically update its iNES / NES 2.0 header.
- Palette ID remapping edits pixel IDs in the selected tile block. It is not a nametable attribute editor or NES subpalette assignment tool.
- The editor's 8×16 and 16×16 modes are grouping/display helpers. They do not emulate console sprite-fetch rules.

---

## License

MIT. See [`LICENSE`](LICENSE).
