//! Add custom tile formats in this file.
//!
//! A format describes how one 8x8 tile is stored in bytes. The current public
//! layouts cover the common planar arrangements used by NES, Game Boy and
//! SNES graphics. See `README.md` before adding a new entry.

use crate::formats::TileFormat;

/// Custom formats shown in the Format selector, after the built-in formats.
/// Keep every `key` unique. The key is used to identify a format internally.
pub const FORMATS: &[TileFormat] = &[
    // Example: a 2 BPP format with two sequential 8-byte bitplanes.
    // TileFormat::new("my-console-2bpp", "My Console / 2 BPP", 2, TileLayout::Sequential),

    // Example: a 4 BPP format where each scanline stores its bitplanes next
    // to one another (plane 0, plane 1, plane 2, plane 3).
    // TileFormat::new("my-interleaved-4bpp", "My Console / 4 BPP", 4, TileLayout::Interleaved),
];
