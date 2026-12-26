use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Rectangle,
    Ellipse,
}


/// Replaces stored pixel IDs according to a lookup table.
///
/// IDs without an entry in `mapping` are preserved unchanged. This operation
/// does not touch display colors; it changes the indexed pixel data itself.
pub fn remap_pixel_ids(pixels: &[u8], mapping: &[u8]) -> Vec<u8> {
    pixels.iter().map(|source| {
        mapping.get(*source as usize).copied().unwrap_or(*source)
    }).collect()
}

/// Obraca kwadratowy obraz pikseli o 90 stopni zgodnie z ruchem wskazówek zegara.
pub fn rotate_clockwise(pixels: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width != height || pixels.len() != width.checked_mul(height)? {
        return None;
    }

    let mut rotated = vec![0; pixels.len()];
    for y in 0..height {
        for x in 0..width {
            let destination_x = height - 1 - y;
            let destination_y = x;
            rotated[destination_y * width + destination_x] = pixels[y * width + x];
        }
    }
    Some(rotated)
}

/// Obraca kwadratowy obraz pikseli o 90 stopni przeciwnie do ruchu wskazówek zegara.
pub fn rotate_counterclockwise(pixels: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width != height || pixels.len() != width.checked_mul(height)? {
        return None;
    }

    let mut rotated = vec![0; pixels.len()];
    for y in 0..height {
        for x in 0..width {
            let destination_x = y;
            let destination_y = width - 1 - x;
            rotated[destination_y * width + destination_x] = pixels[y * width + x];
        }
    }
    Some(rotated)
}

/// Rasteruje narzędzie kształtu do unikalnej listy współrzędnych pikseli.
/// Współrzędne końcowe są przycinane do prostokąta obrazu.
pub fn rasterize_shape(
    kind: ShapeKind,
    width: usize,
    height: usize,
    start: (usize, usize),
    end: (usize, usize),
) -> Vec<(usize, usize)> {
    if width == 0 || height == 0 {
        return Vec::new();
    }

    let clamp = |point: (usize, usize)| (point.0.min(width - 1), point.1.min(height - 1));
    let (sx, sy) = clamp(start);
    let (ex, ey) = clamp(end);
    let (x0, x1) = (sx.min(ex), sx.max(ex));
    let (y0, y1) = (sy.min(ey), sy.max(ey));
    let mut points = BTreeSet::new();

    match kind {
        ShapeKind::Line => add_line(&mut points, (sx, sy), (ex, ey)),
        ShapeKind::Rectangle => {
            add_line(&mut points, (x0, y0), (x1, y0));
            add_line(&mut points, (x1, y0), (x1, y1));
            add_line(&mut points, (x1, y1), (x0, y1));
            add_line(&mut points, (x0, y1), (x0, y0));
        }
        ShapeKind::Ellipse => add_ellipse(&mut points, x0, y0, x1, y1),
    }

    points.into_iter().collect()
}

fn add_line(points: &mut BTreeSet<(usize, usize)>, start: (usize, usize), end: (usize, usize)) {
    let (mut x0, mut y0) = (start.0 as isize, start.1 as isize);
    let (x1, y1) = (end.0 as isize, end.1 as isize);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut error = dx + dy;

    loop {
        points.insert((x0 as usize, y0 as usize));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let twice_error = 2 * error;
        if twice_error >= dy {
            error += dy;
            x0 += sx;
        }
        if twice_error <= dx {
            error += dx;
            y0 += sy;
        }
    }
}

fn add_ellipse(points: &mut BTreeSet<(usize, usize)>, x0: usize, y0: usize, x1: usize, y1: usize) {
    if x0 == x1 || y0 == y1 {
        add_line(points, (x0, y0), (x1, y1));
        return;
    }

    // Scan both horizontal and vertical extents. This keeps small ellipses
    // symmetrical and avoids holes when the bounding box is very flat.
    let cx = (x0 as f64 + x1 as f64) / 2.0;
    let cy = (y0 as f64 + y1 as f64) / 2.0;
    let rx = (x1 - x0) as f64 / 2.0;
    let ry = (y1 - y0) as f64 / 2.0;

    for y in y0..=y1 {
        let ny = (y as f64 - cy) / ry;
        let remaining = 1.0 - ny * ny;
        if remaining >= 0.0 {
            let dx = rx * remaining.sqrt();
            let left = (cx - dx).round().clamp(x0 as f64, x1 as f64) as usize;
            let right = (cx + dx).round().clamp(x0 as f64, x1 as f64) as usize;
            points.insert((left, y));
            points.insert((right, y));
        }
    }

    for x in x0..=x1 {
        let nx = (x as f64 - cx) / rx;
        let remaining = 1.0 - nx * nx;
        if remaining >= 0.0 {
            let dy = ry * remaining.sqrt();
            let top = (cy - dy).round().clamp(y0 as f64, y1 as f64) as usize;
            let bottom = (cy + dy).round().clamp(y0 as f64, y1 as f64) as usize;
            points.insert((x, top));
            points.insert((x, bottom));
        }
    }
}

/// Wypełnienie kubełkiem. Obszar ograniczony jest do przekazanej tablicy pikseli.
/// Zwraca liczbę zmienionych pikseli; sąsiedztwo jest czterokierunkowe.
pub fn flood_fill(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    start_x: usize,
    start_y: usize,
    replacement: u8,
) -> usize {
    if width == 0 || height == 0 || pixels.len() != width.saturating_mul(height)
        || start_x >= width || start_y >= height
    {
        return 0;
    }

    let start = start_y * width + start_x;
    let target = pixels[start];
    if target == replacement {
        return 0;
    }

    let mut queue = VecDeque::new();
    queue.push_back((start_x, start_y));
    pixels[start] = replacement;
    let mut changed = 0;

    while let Some((x, y)) = queue.pop_front() {
        changed += 1;
        let neighbours = [
            x.checked_sub(1).map(|nx| (nx, y)),
            (x + 1 < width).then_some((x + 1, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            (y + 1 < height).then_some((x, y + 1)),
        ];

        for (nx, ny) in neighbours.into_iter().flatten() {
            let index = ny * width + nx;
            if pixels[index] == target {
                pixels[index] = replacement;
                queue.push_back((nx, ny));
            }
        }
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaps_all_pixels_with_matching_source_id() {
        let pixels = [0x00, 0x11, 0x02, 0x11, 0x01];
        let mut mapping: Vec<u8> = (0..256).map(|id| id as u8).collect();
        mapping[0x11] = 0x01;
        assert_eq!(remap_pixel_ids(&pixels, &mapping), vec![0x00, 0x01, 0x02, 0x01, 0x01]);
    }

    #[test]
    fn leaves_ids_unchanged_when_lookup_is_short() {
        assert_eq!(remap_pixel_ids(&[0, 1, 2, 3], &[0, 2]), vec![0, 2, 2, 3]);
    }

    #[test]
    fn rotates_clockwise() {
        let input = [1, 2, 3, 4];
        assert_eq!(rotate_clockwise(&input, 2, 2), Some(vec![3, 1, 4, 2]));
    }

    #[test]
    fn rotates_counterclockwise() {
        let input = [1, 2, 3, 4];
        assert_eq!(rotate_counterclockwise(&input, 2, 2), Some(vec![2, 4, 1, 3]));
    }

    #[test]
    fn rejects_non_square_rotation() {
        assert_eq!(rotate_clockwise(&[1, 2, 3, 4, 5, 6], 2, 3), None);
    }

    #[test]
    fn fills_only_connected_pixels() {
        let mut pixels = vec![
            1, 1, 0, 0,
            1, 0, 0, 1,
            0, 0, 1, 1,
        ];
        let changed = flood_fill(&mut pixels, 4, 3, 0, 0, 2);
        assert_eq!(changed, 3);
        assert_eq!(pixels, vec![
            2, 2, 0, 0,
            2, 0, 0, 1,
            0, 0, 1, 1,
        ]);
    }

    #[test]
    fn fill_is_noop_when_colour_is_already_selected() {
        let mut pixels = vec![1, 1, 1, 1];
        assert_eq!(flood_fill(&mut pixels, 2, 2, 0, 0, 1), 0);
        assert_eq!(pixels, vec![1, 1, 1, 1]);
    }

    #[test]
    fn line_uses_bresenham_and_clips_to_canvas() {
        let pixels = rasterize_shape(ShapeKind::Line, 4, 4, (0, 0), (3, 3));
        assert_eq!(pixels, vec![(0, 0), (1, 1), (2, 2), (3, 3)]);
    }

    #[test]
    fn rectangle_contains_four_edges_without_duplicates() {
        let pixels = rasterize_shape(ShapeKind::Rectangle, 3, 3, (0, 0), (2, 2));
        assert_eq!(pixels.len(), 8);
        assert!(!pixels.contains(&(1, 1)));
    }

    #[test]
    fn ellipse_stays_inside_bounds_and_has_extremes() {
        let pixels = rasterize_shape(ShapeKind::Ellipse, 7, 5, (1, 1), (5, 3));
        assert!(pixels.contains(&(1, 2)));
        assert!(pixels.contains(&(5, 2)));
        assert!(pixels.contains(&(3, 1)));
        assert!(pixels.contains(&(3, 3)));
        assert!(pixels.iter().all(|(x, y)| (1..=5).contains(x) && (1..=3).contains(y)));
    }

    #[test]
    fn ellipse_accepts_drag_from_bottom_right_to_top_left() {
        let forward = rasterize_shape(ShapeKind::Ellipse, 8, 8, (1, 2), (6, 5));
        let reverse = rasterize_shape(ShapeKind::Ellipse, 8, 8, (6, 5), (1, 2));
        assert_eq!(forward, reverse);
    }
}
