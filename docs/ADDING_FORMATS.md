# Adding a tile format

The format registry is designed so ordinary formats can be added in one file: `src/user/formats.rs`.

## 1. Choose the byte layout

A tile is always 8×8 pixels. The format decides how its bitplanes are laid out in the file.

| `TileLayout` | Meaning | Existing example |
|---|---|---|
| `Sequential` | One complete 8-byte bitplane after another | NES 2 BPP |
| `Interleaved` | Plane bytes are adjacent per scanline | Game Boy 2 BPP |
| `Paired` | Bitplanes are stored in adjacent 16-byte pairs | SNES 2/4/8 BPP |

Each bitplane contributes one bit to every pixel. For example, 2 BPP produces pixel IDs 0–3, 4 BPP produces IDs 0–15, and 8 BPP produces IDs 0–255.

## 2. Add a registry entry

Open `src/user/formats.rs` and add a `TileFormat::new(...)` entry to `FORMATS`:

```rust
use crate::formats::{TileFormat, TileLayout};

pub const FORMATS: &[TileFormat] = &[
    TileFormat::new(
        "my-console-2bpp",       // unique key; use lowercase and hyphens
        "My Console / 2 BPP",    // UI label
        2,                        // bits per pixel
        TileLayout::Sequential,   // bitplane byte layout
    ),
];
```

The Format selector reads this array automatically. No changes to `app.rs` are needed.

### What each field means

- `key`: stable internal identifier. Keep it unique across built-in and custom formats.
- `name`: human-readable label displayed in the UI.
- `bpp`: number of bitplanes, from 1 to 8.
- `layout`: one of the supported byte layouts above.

The tile byte size is `8 * bpp`. The pixel color count is `1 << bpp`.

## 3. Verify the decoder

Add tests in `src/formats.rs` or in a module beside your new implementation. A good test should:

1. Set one known bit in each bitplane.
2. Decode the tile and check the exact pixel ID and x/y coordinate.
3. Call `set_pixel` and verify the resulting bytes.
4. Check the first and last pixel in a scanline to catch MSB/LSB ordering mistakes.

Run:

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## 4. When the three layouts are not enough

Do not try to force an incompatible format into the wrong layout. Add a new `TileLayout` variant in `src/formats.rs`, then update `TileFormat::plane_byte_index` with the byte offset for every `(plane, y)` pair. Add a decode/write test before registering it in `src/user/formats.rs`.

The current editor expects each tile to be independently addressable and to contain exactly 8×8 pixels. Formats with compressed tiles, swizzled tile groups, delta encoding, or game-specific compression need a separate decoder/encoder layer; they are not represented by `TileLayout` alone.
