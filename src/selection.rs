#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode { Tile8x8, Sprite8x16, Block16x16 }

pub fn group_shape(mode: DisplayMode, selection_size: usize) -> (usize, usize) {
    let (base_x, base_y) = match mode {
        DisplayMode::Tile8x8 => (1, 1),
        DisplayMode::Sprite8x16 => (1, 2),
        DisplayMode::Block16x16 => (2, 2),
    };
    let side = selection_size.clamp(1, 4);
    (base_x * side, base_y * side)
}

pub fn selection_origin(tile_index: usize, tile_count: usize, group_w: usize, group_h: usize, columns: usize) -> usize {
    if tile_count == 0 { return 0; }

    let columns = columns.max(1);
    let group_w = group_w.max(1);
    let group_h = group_h.max(1);
    if group_w > columns { return 0; }

    let mut tile_x = (tile_index % columns).min(columns - group_w);
    let mut tile_y = (tile_index / columns).min((tile_count - 1) / columns);

    // Keep the entire selection inside the available tile range. This also
    // handles a final row that is only partially filled.
    loop {
        let last_index = tile_y
            .saturating_add(group_h - 1)
            .saturating_mul(columns)
            .saturating_add(tile_x)
            .saturating_add(group_w - 1);

        if last_index < tile_count {
            return tile_y * columns + tile_x;
        }

        if tile_y > 0 {
            tile_y -= 1;
        } else if tile_x > 0 {
            tile_x -= 1;
        } else {
            return 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_sizes() {
        assert_eq!(group_shape(DisplayMode::Tile8x8, 1), (1, 1));
        assert_eq!(group_shape(DisplayMode::Tile8x8, 4), (4, 4));
        assert_eq!(group_shape(DisplayMode::Sprite8x16, 2), (2, 4));
        assert_eq!(group_shape(DisplayMode::Block16x16, 2), (4, 4));
    }

    #[test]
    fn free_tile_by_tile_movement() {
        assert_eq!(selection_origin(0, 512, 2, 2, 16), 0);
        assert_eq!(selection_origin(1, 512, 2, 2, 16), 1);
        assert_eq!(selection_origin(17, 512, 2, 2, 16), 17);
        assert_eq!(selection_origin(15, 512, 3, 3, 16), 13);
        assert_eq!(selection_origin(511, 512, 3, 3, 16), 29 * 16 + 13);
    }

    #[test]
    fn clamps_selection_inside_partial_last_row() {
        assert_eq!(selection_origin(258, 259, 1, 1, 16), 258);
        assert_eq!(selection_origin(258, 259, 4, 4, 16), 12 * 16 + 2);
        assert_eq!(selection_origin(19, 20, 3, 2, 16), 1);
    }

    #[test]
    fn oversized_selection_falls_back_to_first_tile() {
        assert_eq!(selection_origin(5, 3, 4, 4, 16), 0);
    }
}
