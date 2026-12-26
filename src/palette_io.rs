//! Import and export palette files.
//!
//! The native `.chrpal` text format is intentionally human-editable. JASC-PAL
//! text palettes, common NES RGB `.pal` tables, SNES BGR555 `.pal` tables and
//! raw RGB triplet files are also accepted on import.

use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteFile {
    pub name: String,
    /// One to four banks. Each color is `[red, green, blue]`.
    pub banks: Vec<Vec<[u8; 3]>>,
}

pub fn parse_palette_file(bytes: &[u8], fallback_name: &str) -> Result<PaletteFile, String> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
        let looks_like_header = first.eq_ignore_ascii_case("JASC-PAL")
            || first.eq_ignore_ascii_case("CHRSTUDIO-PAL 1")
            || first.eq_ignore_ascii_case("CHRSTUDIODX PALETTE V1");
        let looks_like_palette_text = text.lines().map(str::trim).all(|line| {
            line.is_empty()
                || line.starts_with(';')
                || line.starts_with("//")
                || line.eq_ignore_ascii_case("CHRSTUDIO-PAL 1")
                || line.eq_ignore_ascii_case("CHRSTUDIODX PALETTE V1")
                || line.eq_ignore_ascii_case("JASC-PAL")
                || line.eq_ignore_ascii_case("0100")
                || line.split_once('=').is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("name"))
                || (line.starts_with('[') && line.ends_with(']'))
                || parse_color_line(line).is_some()
        });
        if !text.contains('\0') && (looks_like_header || looks_like_palette_text) {
            return parse_text_palette(text, fallback_name);
        }
    }
    parse_binary_palette(bytes, fallback_name)
}

fn parse_text_palette(text: &str, fallback_name: &str) -> Result<PaletteFile, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let first = lines.iter().copied().find(|line| !line.is_empty()).unwrap_or("");

    if first.eq_ignore_ascii_case("JASC-PAL") {
        return parse_jasc_palette(&lines, fallback_name);
    }

    let mut name = fallback_name.to_string();
    let mut banks: Vec<Vec<[u8; 3]>> = vec![Vec::new()];
    let mut active_bank = 0usize;

    for line in lines {
        if line.is_empty() || line.starts_with(";") || line.starts_with("//") {
            continue;
        }
        if line.eq_ignore_ascii_case("CHRSTUDIO-PAL 1")
            || line.eq_ignore_ascii_case("CHRSTUDIODX PALETTE V1")
        {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if !key.trim().eq_ignore_ascii_case("name") {
                // Not a palette metadata line; the normal color parser below
                // will produce a useful message for unsupported syntax.
            } else {
                let value = value.trim();
                if !value.is_empty() {
                    name = value.to_string();
                }
                continue;
            }
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            let Some(number) = section.strip_prefix("bank") else {
                return Err(format!("Nieznana sekcja palety: [{section}]. Użyj [Bank 1] do [Bank 4]."));
            };
            let bank_number = number.trim().parse::<usize>()
                .map_err(|_| format!("Nieprawidłowa sekcja banku: [{section}]."))?;
            if !(1..=4).contains(&bank_number) {
                return Err("Plik CHRstudioDX może zawierać od 1 do 4 banków palety.".into());
            }
            active_bank = bank_number - 1;
            while banks.len() <= active_bank {
                banks.push(Vec::new());
            }
            continue;
        }

        let content = line.split(";").next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        if let Some(color) = parse_color_line(content) {
            if banks[active_bank].len() >= 256 {
                return Err(format!("Bank {} zawiera więcej niż 256 kolorów.", active_bank + 1));
            }
            banks[active_bank].push(color);
        } else if content.starts_with('#') {
            return Err(format!("Nieprawidłowy kolor w pliku palety: {content}"));
        } else {
            return Err(format!("Nie rozpoznaję wiersza palety: {content}"));
        }
    }

    if banks.is_empty() || banks.iter().all(Vec::is_empty) {
        return Err("Plik palety nie zawiera żadnych kolorów.".into());
    }
    if banks.iter().any(Vec::is_empty) {
        return Err("W pliku znaleziono pusty bank palety. Każdy zadeklarowany bank musi zawierać kolor.".into());
    }

    Ok(PaletteFile { name, banks })
}

fn parse_jasc_palette(lines: &[&str], fallback_name: &str) -> Result<PaletteFile, String> {
    if lines.len() < 3 || lines[1] != "0100" {
        return Err("Nieprawidłowy nagłówek JASC-PAL. Oczekiwano wersji 0100.".into());
    }
    let count = lines[2].parse::<usize>()
        .map_err(|_| "Nieprawidłowa liczba kolorów w JASC-PAL.".to_string())?;
    if count == 0 || count > 256 || lines.len() < 3 + count {
        return Err("JASC-PAL musi zawierać od 1 do 256 kompletnych kolorów RGB.".into());
    }

    let mut colors = Vec::with_capacity(count);
    for (index, line) in lines.iter().skip(3).take(count).enumerate() {
        let values: Vec<u8> = line.split_whitespace()
            .map(|part| part.parse::<u8>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| format!("Nieprawidłowy kolor RGB w wierszu {}.", index + 4))?;
        if values.len() != 3 {
            return Err(format!("Wiersz {} musi zawierać trzy wartości RGB.", index + 4));
        }
        colors.push([values[0], values[1], values[2]]);
    }

    Ok(PaletteFile { name: fallback_name.to_string(), banks: vec![colors] })
}

fn parse_binary_palette(bytes: &[u8], fallback_name: &str) -> Result<PaletteFile, String> {
    // YY-CHR/SNES palette tables are 256 little-endian 15-bit BGR555 colors.
    // The SNES stores red in bits 0..4, green in 5..9 and blue in 10..14.
    if bytes.len() == 512 {
        let colors = bytes.chunks_exact(2).map(|pair| {
            let value = u16::from_le_bytes([pair[0], pair[1]]) & 0x7FFF;
            let expand = |component: u16| -> u8 {
                let value = component & 0x1F;
                ((value * 255 + 15) / 31) as u8
            };
            [
                expand(value),
                expand(value >> 5),
                expand(value >> 10),
            ]
        }).collect();
        return Ok(PaletteFile { name: fallback_name.to_string(), banks: vec![colors] });
    }

    // Common NES emulator .pal files contain 64 RGB triplets (192 bytes).
    // Generic raw RGB palettes use the same unambiguous three-byte layout.
    if bytes.is_empty() || !bytes.len().is_multiple_of(3) {
        return Err("Nieznany format palety. Obsługiwane są .chrpal, JASC-PAL, RGB24 (3 bajty na kolor), NES 64×RGB (.pal, 192 B) i SNES BGR555 (.pal, 512 B).".into());
    }
    let count = bytes.len() / 3;
    if count > 256 {
        return Err("Surowa paleta RGB może zawierać maksymalnie 256 kolorów.".into());
    }
    let colors = bytes.chunks_exact(3)
        .map(|rgb| [rgb[0], rgb[1], rgb[2]])
        .collect();
    Ok(PaletteFile { name: fallback_name.to_string(), banks: vec![colors] })
}

fn parse_color_line(line: &str) -> Option<[u8; 3]> {
    let value = line.trim();
    let hex = value.strip_prefix('#')
        .or_else(|| value.strip_prefix("0x"))
        .or_else(|| value.strip_prefix("0X"))
        .or(Some(value));
    if let Some(hex) = hex {
        if (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some([red, green, blue]);
        }
    }

    let values: Vec<u8> = value.replace(',', " ").split_whitespace()
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;

    // Do not use `then_some([values[0], ...])` here: `then_some` evaluates
    // its argument eagerly, so malformed lines with fewer than three values
    // would panic while the text-format detector is checking a JASC-PAL file.
    match values.as_slice() {
        [red, green, blue] => Some([*red, *green, *blue]),
        _ => None,
    }
}

pub fn encode_chrpal(palette: &PaletteFile) -> String {
    let mut output = String::new();
    output.push_str("CHRSTUDIO-PAL 1\n");
    let safe_name = palette.name.replace('\n', " ").replace('\r', " ");
    let _ = writeln!(output, "name={safe_name}");
    for (bank_index, bank) in palette.banks.iter().take(4).enumerate() {
        let _ = writeln!(output, "\n[Bank {}]", bank_index + 1);
        for [red, green, blue] in bank.iter().take(256) {
            let _ = writeln!(output, "#{red:02X}{green:02X}{blue:02X}");
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_chrpal_sanitizes_newlines_in_palette_name() {
        let palette = PaletteFile {
            name: "My\nPalette\rInjected".to_string(),
            banks: vec![vec![[0, 0, 0]]],
        };

        let encoded = encode_chrpal(&palette);
        assert!(encoded.contains("name=My Palette Injected\n"));
        assert!(!encoded.contains("\r"));
        assert_eq!(encoded.lines().filter(|line| line.starts_with("name=")).count(), 1);
    }

    #[test]
    fn parses_chrpal_with_four_banks() {
        let input = "CHRSTUDIO-PAL 1\nname=Test\n[Bank 1]\n#000000\n#FFFFFF\n[Bank 2]\n255 0 0\n";
        let parsed = parse_palette_file(input.as_bytes(), "fallback").unwrap();
        assert_eq!(parsed.name, "Test");
        assert_eq!(parsed.banks, vec![vec![[0, 0, 0], [255, 255, 255]], vec![[255, 0, 0]]]);
    }

    #[test]
    fn parses_jasc_pal() {
        let input = "JASC-PAL\n0100\n2\n0 0 0\n255 128 64\n";
        let parsed = parse_palette_file(input.as_bytes(), "JASC").unwrap();
        assert_eq!(parsed.banks[0], vec![[0, 0, 0], [255, 128, 64]]);
    }

    #[test]
    fn parses_bare_hex_rgb_lines() {
        let parsed = parse_palette_file(b"FF0000\n00FF00\n0000FF\n", "Hex").unwrap();
        assert_eq!(parsed.banks[0], vec![[255, 0, 0], [0, 255, 0], [0, 0, 255]]);
    }

    #[test]
    fn parse_color_line_rejects_wrong_component_counts_without_panicking() {
        assert_eq!(parse_color_line("0"), None);
        assert_eq!(parse_color_line("0 0"), None);
        assert_eq!(parse_color_line("0 0 0 0"), None);
        assert_eq!(parse_color_line("0 0 0"), Some([0, 0, 0]));
    }

    #[test]
    fn parses_raw_rgb_triplets() {
        let parsed = parse_palette_file(&[0, 1, 2, 255, 254, 253], "Raw").unwrap();
        assert_eq!(parsed.banks[0], vec![[0, 1, 2], [255, 254, 253]]);
    }

    #[test]
    fn parses_nes_64_color_rgb_palette() {
        let mut bytes = vec![0u8; 64 * 3];
        bytes[0..3].copy_from_slice(&[12, 34, 56]);
        bytes[3..6].copy_from_slice(&[78, 90, 123]);
        let parsed = parse_palette_file(&bytes, "NES palette").unwrap();
        assert_eq!(parsed.banks[0].len(), 64);
        assert_eq!(parsed.banks[0][0], [12, 34, 56]);
        assert_eq!(parsed.banks[0][1], [78, 90, 123]);
    }

    #[test]
    fn parses_snes_bgr555_palette() {
        let mut bytes = vec![0u8; 512];
        bytes[0..8].copy_from_slice(&[
            0x1F, 0x00, // red
            0xE0, 0x03, // green
            0x00, 0x7C, // blue
            0xFF, 0x7F, // white
        ]);
        let parsed = parse_palette_file(&bytes, "SNES palette").unwrap();
        assert_eq!(parsed.banks[0].len(), 256);
        assert_eq!(parsed.banks[0][0], [255, 0, 0]);
        assert_eq!(parsed.banks[0][1], [0, 255, 0]);
        assert_eq!(parsed.banks[0][2], [0, 0, 255]);
        assert_eq!(parsed.banks[0][3], [255, 255, 255]);
    }

    #[test]
    fn chrpal_round_trip() {
        let original = PaletteFile {
            name: "Round trip".into(),
            banks: vec![vec![[1, 2, 3], [4, 5, 6]], vec![[7, 8, 9]]],
        };
        let encoded = encode_chrpal(&original);
        let decoded = parse_palette_file(encoded.as_bytes(), "fallback").unwrap();
        assert_eq!(decoded, original);
    }
}
