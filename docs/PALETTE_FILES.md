# Palette file formats

CHRstudioDX can load external palettes using **Palette → Load palette…** and save the current palette using **Palette → Save palette as…**.

## Native `.chrpal` format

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

## JASC-PAL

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

## NES `.pal` (64 × RGB24)

A common NES emulator palette file is 192 bytes: 64 colors, each stored as three bytes in `R, G, B` order. CHRstudioDX reads this as a 64-color source table. In a 2 BPP NES format, the tile itself still has only four pixel IDs; the source table is a color library, not 64 IDs addressable by one tile.

## SNES / YY-CHR `.pal` (256 × BGR555)

A 512-byte file is read as 256 little-endian 15-bit SNES colors. Each color is a 16-bit word:

- bits 0–4: red (5 bits)
- bits 5–9: green (5 bits)
- bits 10–14: blue (5 bits)
- bit 15: unused

The importer expands each 5-bit channel to 8-bit RGB. This matches the SNES CGRAM color word layout. <https://snes.nesdev.org/wiki/Palettes>

## Raw RGB triplets

A binary palette can also be loaded when it contains consecutive RGB bytes:

```text
R G B  R G B  R G B ...
```

The file length must be divisible by 3 and contain no more than 256 colors. This is a simple RGB triplet format, not a universal interpretation of every `.pal` file. The importer recognizes 192-byte NES RGB tables and 512-byte SNES BGR555 tables before applying the generic RGB24 rule.

## Source color table

When a loaded palette contains more colors than the active tile format can store (for example 64 NES hardware colors while editing 2 BPP tiles), the palette panel displays a separate source-color grid.

1. Click a color slot in P1, P2, P3 or P4. This chooses the pixel ID whose display color you want to change.
2. Click a color in **Source color table**.
3. The selected display slot receives that RGB value. The source table remains unchanged so you can reuse its colors.

This works like a small color library. It does not rewrite the pixel IDs in the binary graphics file.

## YY-CHR `.dat` palette sets

YY-CHR uses `.dat` as a palette-set/index mapping, separate from the RGB `.pal` file. For NES, those entries refer to hardware palette indexes rather than storing RGB colors. CHRstudioDX 0.6.9 does not import `.dat` files yet. Do not load a `.dat` file as RGB data; use the `.pal` color table or convert the desired four-color banks into `.chrpal` for now. <https://w.atwiki.jp/yychr/pages/22.html>

## Example file

See [examples/palettes/nes-demo.chrpal](../examples/palettes/nes-demo.chrpal).
