/// Byte layout used by a planar 8×8 tile.
///
/// - `Sequential`: one complete 8-byte bitplane after another (NES, 1 BPP).
/// - `Interleaved`: bitplane bytes are adjacent for each scanline (Game Boy).
/// - `Paired`: bitplanes are stored in adjacent 16-byte pairs (SNES).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileLayout {
    Sequential,
    Interleaved,
    Paired,
}

/// Describes how one 8×8 tile is stored in the binary document.
#[derive(Clone, Copy, Debug)]
pub struct TileFormat {
    /// Unique short identifier, for example `nes` or `my-console-2bpp`.
    pub key: &'static str,
    /// User-facing name shown in the Format selector.
    pub name: &'static str,
    /// Number of bitplanes. The supported range is 1 through 8.
    pub bpp: usize,
    /// Byte arrangement of the bitplanes.
    pub layout: TileLayout,
}

impl TileFormat {
    /// Creates a format definition that can be added to `src/user/formats.rs`.
    ///
    /// `bpp` is clamped by the custom-format UI to 1..=8. Keep format keys
    /// unique because they identify formats in application state.
    pub const fn new(key: &'static str, name: &'static str, bpp: usize, layout: TileLayout) -> Self {
        Self { key, name, bpp, layout }
    }

    pub const fn bytes_per_tile(self) -> usize { 8 * self.bpp }
    pub const fn color_count(self) -> usize { 1 << self.bpp }

    pub fn decode(self, data: &[u8], offset: usize) -> [[u8; 8]; 8] {
        let mut pixels = [[0u8; 8]; 8];
        for y in 0..8 {
            for x in 0..8 {
                let mut value = 0u8;
                let mask = 1u8 << (7 - x);
                for plane in 0..self.bpp {
                    let index = self.plane_byte_index(plane, y);
                    if let Some(byte) = data.get(offset.saturating_add(index)) {
                        if byte & mask != 0 { value |= 1 << plane; }
                    }
                }
                pixels[y][x] = value;
            }
        }
        pixels
    }

    pub fn set_pixel(self, data: &mut [u8], offset: usize, x: usize, y: usize, value: u8) -> Vec<usize> {
        if x >= 8 || y >= 8 || offset.checked_add(self.bytes_per_tile()).is_none_or(|end| end > data.len()) {
            return Vec::new();
        }
        let value = value.min((self.color_count() - 1) as u8);
        let mask = 1u8 << (7 - x);
        let mut changed = Vec::new();
        for plane in 0..self.bpp {
            let index = offset + self.plane_byte_index(plane, y);
            let old = data[index];
            let new = if value & (1 << plane) != 0 { old | mask } else { old & !mask };
            if old != new {
                data[index] = new;
                changed.push(index);
            }
        }
        changed
    }

    fn plane_byte_index(self, plane: usize, y: usize) -> usize {
        match self.layout {
            TileLayout::Sequential => plane * 8 + y,
            TileLayout::Interleaved => y * self.bpp + plane,
            TileLayout::Paired => {
                if self.bpp % 2 == 1 && plane == self.bpp - 1 {
                    (self.bpp / 2) * 16 + y
                } else {
                    (plane / 2) * 16 + y * 2 + plane % 2
                }
            }
        }
    }
}

pub const FORMATS: [TileFormat; 6] = [
    TileFormat::new("1bpp", "1-bit / 1 BPP", 1, TileLayout::Sequential),
    TileFormat::new("nes", "Nintendo NES / 2 BPP", 2, TileLayout::Sequential),
    TileFormat::new("gb", "Game Boy / 2 BPP", 2, TileLayout::Interleaved),
    TileFormat::new("snes2", "SNES / 2 BPP", 2, TileLayout::Paired),
    TileFormat::new("snes4", "SNES / 4 BPP", 4, TileLayout::Paired),
    TileFormat::new("snes8", "SNES / 8 BPP", 8, TileLayout::Paired),
];

pub fn custom_format(bpp: usize, layout: TileLayout) -> TileFormat {
    // Custom formats use the same decoder contract. The name is static to keep
    // the profile copyable; the active values are also displayed in the UI.
    TileFormat::new("custom", "Custom planar", bpp.clamp(1, 8), layout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nes_plane_order_and_bit_order() {
        let mut data = vec![0; 16];
        data[0] = 0b1000_0001;
        // Bit 1 maps to x=6 because NES pixels are read MSB-first.
        data[8] = 0b0000_0010;
        let pixels = FORMATS[1].decode(&data, 0);
        assert_eq!(pixels[0][0], 1);
        assert_eq!(pixels[0][1], 0);
        assert_eq!(pixels[0][6], 2);
        assert_eq!(pixels[0][7], 1);
    }

    #[test]
    fn game_boy_interleaved_planes() {
        let mut data = vec![0; 16];
        data[0] = 0b1000_0000;
        data[1] = 0b0100_0000;
        let pixels = FORMATS[2].decode(&data, 0);
        assert_eq!(pixels[0][0], 1);
        assert_eq!(pixels[0][1], 2);
    }

    #[test]
    fn snes_four_bpp_pairs() {
        let mut data = vec![0; 32];
        data[0] = 0b1000_0000;
        data[1] = 0b0100_0000;
        data[16] = 0b0010_0000;
        data[17] = 0b0001_0000;
        let pixels = FORMATS[4].decode(&data, 0);
        assert_eq!(&pixels[0][0..4], &[1, 2, 4, 8]);
    }

    #[test]
    fn writes_expected_nes_bitplanes() {
        let mut data = vec![0; 16];
        let changed = FORMATS[1].set_pixel(&mut data, 0, 3, 5, 3);
        assert_eq!(changed, vec![5, 13]);
        assert_eq!(FORMATS[1].decode(&data, 0)[5][3], 3);
    }
}
