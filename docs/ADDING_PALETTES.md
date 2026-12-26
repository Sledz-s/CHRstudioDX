# Adding a built-in palette

Built-in palette presets live in `src/user/palettes.rs`. This is the recommended place for palettes you want to contribute to the repository.

## Palette definition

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

## Naming

Use a unique lowercase `key` with hyphens. Use a short clear `name`. Avoid reusing the names of built-in presets because the UI uses names to load definitions.

## Testing

After adding a palette, run `cargo test` and open the application. Check the palette with a 2 BPP format and a higher-depth format if it contains more than four colors.

## User-loaded palettes

Users do not need to modify Rust source to use their own palettes. They can choose **Palette → Load palette…** and load `.chrpal`, JASC-PAL or raw RGB triplets. The native text format is described in [PALETTE_FILES.md](PALETTE_FILES.md).
