use eframe::egui::Color32;

/// Built-in palette definition intended for small user extensions.
///
/// Each bank contains RGB triples. One bank is repeated across P1–P4; provide
/// up to four banks to define each bank independently.
#[derive(Clone, Copy, Debug)]
pub struct PaletteDefinition {
    pub key: &'static str,
    pub name: &'static str,
    pub banks: &'static [&'static [[u8; 3]]],
}

pub const PRESET_NAMES: [&str; 13] = [
    "Grayscale", "NES - Classic", "NES - Famicom", "NES - Pastel", "NES - Night",
    "Game Boy DMG", "Game Boy Pocket", "Amber CRT", "Terminal Green",
    "CGA Cyan/Magenta", "PICO-8", "Sweetie 16", "DawnBringer 16",
];

pub fn all_palette_names() -> Vec<&'static str> {
    PRESET_NAMES.iter().copied()
        .chain(crate::user::palettes::PALETTES.iter().map(|palette| palette.name))
        .collect()
}

fn preset_values(name: &str) -> &'static [&'static str] {
    match name {
        "NES - Classic" => &["#0F0F0F", "#FCFCFC", "#00A800", "#F83800"],
        "NES - Famicom" => &["#000000", "#FFFFFF", "#7C7C7C", "#BCBCBC"],
        "NES - Pastel" => &["#202038", "#F8E8D0", "#78B8A0", "#D87878"],
        "NES - Night" => &["#090B20", "#4B4F86", "#A7A4C8", "#F2E9D8"],
        "Game Boy DMG" => &["#0F380F", "#306230", "#8BAC0F", "#9BBC0F"],
        "Game Boy Pocket" => &["#000000", "#545454", "#A8A8A8", "#FFFFFF"],
        "Amber CRT" => &["#1A0F00", "#6B3B00", "#C98200", "#FFD680"],
        "Terminal Green" => &["#061A0D", "#14532D", "#4ADE80", "#D1FAE5"],
        "CGA Cyan/Magenta" => &["#000000", "#55FFFF", "#FF55FF", "#FFFFFF"],
        "PICO-8" => &[
            "#000000", "#1D2B53", "#7E2553", "#008751", "#AB5236", "#5F574F", "#C2C3C7", "#FFF1E8",
            "#FF004D", "#FFA300", "#FFEC27", "#00E436", "#29ADFF", "#83769C", "#FF77A8", "#FFCCAA",
        ],
        "Sweetie 16" => &[
            "#1A1C2C", "#5D275D", "#B13E53", "#EF7D57", "#FFCD75", "#A7F070", "#38B764", "#257179",
            "#29366F", "#3B5DC9", "#41A6F6", "#73EFF7", "#F4F4F4", "#94B0C2", "#566C86", "#333C57",
        ],
        "DawnBringer 16" => &[
            "#140C1C", "#442434", "#30346D", "#4E4A4E", "#854C30", "#346524", "#D04648", "#757161",
            "#597DCE", "#D27D2C", "#8595A1", "#6DAA2C", "#D2AA99", "#6DC2CA", "#DAD45E", "#DEDEE6",
        ],
        _ => &["#101010", "#555555", "#AAAAAA", "#F4F4F4"],
    }
}

fn parse_hex(value: &str) -> Color32 {
    let raw = value.trim_start_matches('#');
    if raw.len() == 6 {
        if let Ok(v) = u32::from_str_radix(raw, 16) {
            return Color32::from_rgb(((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8);
        }
    }
    Color32::WHITE
}

pub fn build_palette(name: &str, color_count: usize) -> Vec<Color32> {
    let color_count = color_count.max(1);
    let values = preset_values(name);
    let mut colors: Vec<Color32> = values.iter().take(color_count).map(|v| parse_hex(v)).collect();
    while colors.len() < color_count {
        let i = colors.len();
        let v = ((255.0 * i as f32) / (color_count.saturating_sub(1).max(1) as f32)).round() as u8;
        colors.push(Color32::from_gray(v));
    }
    colors
}

fn rgb_to_hsv(color: Color32) -> (f32, f32, f32) {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let h = if delta == 0.0 { 0.0 } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { delta / max };
    (h.rem_euclid(360.0), s, max)
}

fn hsv_to_color(h: f32, s: f32, v: f32) -> Color32 {
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color32::from_rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

fn build_user_palette(definition: &PaletteDefinition, color_count: usize) -> Vec<Vec<Color32>> {
    let fallback = build_banks_from_preset("Grayscale", color_count);
    (0..4).map(|bank_index| {
        let source = definition.banks.get(bank_index)
            .or_else(|| definition.banks.first())
            .copied()
            .unwrap_or(&[]);
        let mut colors: Vec<Color32> = source.iter()
            .take(color_count)
            .map(|rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
            .collect();
        while colors.len() < color_count {
            let index = colors.len();
            colors.push(fallback[bank_index][index]);
        }
        colors
    }).collect()
}

fn build_banks_from_preset(name: &str, color_count: usize) -> Vec<Vec<Color32>> {
    let base = build_palette(name, color_count);
    let hue_shifts = [0.0, 72.0, 156.0, 240.0];
    let value_scales = [1.0, 0.96, 1.04, 0.90];
    let saturation_scales = [1.0, 1.05, 0.92, 1.12];
    (0..4).map(|bank| {
        base.iter().map(|color| {
            if bank == 0 { return *color; }
            let (mut h, mut s, mut v) = rgb_to_hsv(*color);
            let [r, g, b, _] = color.to_srgba_unmultiplied();
            if s > 0.03 { h = (h + hue_shifts[bank]).rem_euclid(360.0); }
            s = (s * saturation_scales[bank]).clamp(0.0, 1.0);
            v = (v * value_scales[bank]).clamp(0.0, 1.0);
            if r == g && g == b { Color32::from_gray(((r as f32 * value_scales[bank]).clamp(0.0, 255.0)) as u8) }
            else { hsv_to_color(h, s, v) }
        }).collect()
    }).collect()
}

pub fn build_banks(name: &str, color_count: usize) -> Vec<Vec<Color32>> {
    let color_count = color_count.max(1);
    if let Some(definition) = crate::user::palettes::PALETTES.iter().find(|palette| {
        palette.key == name || palette.name == name
    }) {
        return build_user_palette(definition, color_count);
    }
    build_banks_from_preset(name, color_count)
}
