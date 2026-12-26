#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NesInfo {
    pub nes2: bool,
    pub trainer_size: usize,
    pub prg_size: usize,
    pub chr_size: usize,
    pub prg_offset: usize,
    pub chr_offset: usize,
    pub mapper: u16,
    pub chr_ram: bool,
    pub valid_chr_range: bool,
}

impl NesInfo {
    /// Returns the absolute file-byte range occupied by CHR-ROM, if it is
    /// present and fully contained in the supplied ROM file.
    pub fn chr_rom_range(&self) -> Option<(usize, usize)> {
        if !self.valid_chr_range || self.chr_size == 0 {
            return None;
        }
        let end = self.chr_offset.checked_add(self.chr_size)?;
        Some((self.chr_offset, end))
    }
}

fn rom_size(lsb: u8, msb_nibble: u8, unit: usize) -> Option<usize> {
    if msb_nibble != 0x0f {
        let count = ((msb_nibble as usize) << 8) | lsb as usize;
        count.checked_mul(unit)
    } else {
        let exponent = (lsb >> 2) as u32;
        let multiplier = (lsb & 3) as usize;
        1usize.checked_shl(exponent)?.checked_mul(2 * multiplier + 1)
    }
}

pub fn inspect_ines(data: &[u8]) -> Option<NesInfo> {
    if data.len() < 16 || &data[0..4] != b"NES\x1a" { return None; }
    let flags6 = data[6];
    let flags7 = data[7];
    let nes2 = flags7 & 0x0c == 0x08;
    let trainer_size = if flags6 & 0x04 != 0 { 512 } else { 0 };
    let (prg_size, chr_size) = if nes2 {
        (
            rom_size(data[4], data[9] & 0x0f, 16 * 1024)?,
            rom_size(data[5], (data[9] >> 4) & 0x0f, 8 * 1024)?,
        )
    } else {
        ((data[4] as usize).checked_mul(16 * 1024)?, (data[5] as usize).checked_mul(8 * 1024)?)
    };
    let prg_offset = 16usize.checked_add(trainer_size)?;
    let chr_offset = prg_offset.checked_add(prg_size)?;
    let mut mapper = ((flags6 >> 4) as u16) | ((flags7 & 0xf0) as u16);
    if nes2 { mapper |= ((data[8] & 0x0f) as u16) << 8; }
    Some(NesInfo {
        nes2,
        trainer_size,
        prg_size,
        chr_size,
        prg_offset,
        chr_offset,
        mapper,
        chr_ram: chr_size == 0,
        valid_chr_range: chr_size > 0 && chr_offset.checked_add(chr_size).is_some_and(|end| end <= data.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ines_chr_range() {
        let mut rom = vec![0; 16 + 16 * 1024 + 8 * 1024];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 1;
        rom[5] = 1;
        let info = inspect_ines(&rom).unwrap();
        assert_eq!(info.prg_offset, 16);
        assert_eq!(info.chr_offset, 16 + 16 * 1024);
        assert!(info.valid_chr_range);
    }

    #[test]
    fn trainer_is_skipped() {
        let mut rom = vec![0; 16 + 512 + 16 * 1024 + 8 * 1024];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 1;
        rom[5] = 1;
        rom[6] = 4;
        assert_eq!(inspect_ines(&rom).unwrap().chr_offset, 16 + 512 + 16 * 1024);
    }
    #[test]
    fn chr_rom_range_excludes_header_prg_and_trainer() {
        let mut rom = vec![0; 16 + 512 + 16 * 1024 + 16 * 1024];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 1;
        rom[5] = 2;
        rom[6] = 4;
        let info = inspect_ines(&rom).unwrap();
        assert_eq!(info.chr_rom_range(), Some((16 + 512 + 16 * 1024, rom.len())));
    }

    #[test]
    fn chr_ram_has_no_file_backed_chr_rom_range() {
        let mut rom = vec![0; 16 + 16 * 1024];
        rom[..4].copy_from_slice(b"NES\x1a");
        rom[4] = 1;
        rom[5] = 0;
        let info = inspect_ines(&rom).unwrap();
        assert!(info.chr_ram);
        assert_eq!(info.chr_rom_range(), None);
    }

}
