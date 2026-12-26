//! Add custom built-in palette presets in this file.
//!
//! Each bank is a list of RGB triples. A palette may define one bank (the
//! editor repeats it to the other banks) or up to four independent banks.
//! See `README.md` for complete examples.

use crate::palettes::PaletteDefinition;

/// Custom palettes shown in the Palette preset selector.
pub const PALETTES: &[PaletteDefinition] = &[
    // Example with one bank:
    // PaletteDefinition {
    //     key: "my-handmade-palette",
    //     name: "My Handmade Palette",
    //     banks: &[
    //         &[
    //             [0x10, 0x10, 0x18], // color ID 00
    //             [0xF0, 0xE8, 0xD8], // color ID 01
    //             [0x68, 0xA8, 0x88], // color ID 02
    //             [0xD8, 0x70, 0x68], // color ID 03
    //         ],
    //     ],
    // },
];
