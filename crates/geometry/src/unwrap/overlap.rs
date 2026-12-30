//! Finds pieces that cover themselves.

use super::charts::Piece;
use super::surface::Surface;
use glam::Vec2;

/// Overlaps below this part of the size of a piece cannot be seen on any picture.
const TOLERANCE: f32 = 1e-4;
/// Cells along each side of the search grid.
const MAX_CELLS: f32 = 400.0;

/// True when no triangle is turned over and no two of them cover the same place.
pub fn is_clean(surface: &Surface, piece: &Piece) -> bool {
    let (min, max) = piece.bounds();
    let size = max - min;
    let limit = size.max_element() * TOLERANCE;
    let mut triangles: Vec<[Vec2; 3]> = Vec::new();
    for (face, uvs) in piece.faces() {
        for triangle in &surface.triangles[face] {
            let [a, b, c] = triangle.map(|k| uvs[k]);
            let area = (b - a).perp_dot(c - a);
            if area < -limit * size.max_element() * TOLERANCE {
                return false;
            }
            // Triangles thinner than the limit cannot cover anything.
            let longest = (b - a).length().max((c - b).length()).max((a - c).length());
            if area > limit * longest {
                triangles.push([a, b, c]);
            }
        }
    }
    let cells = (triangles.len() as f32).sqrt().ceil().clamp(1.0, MAX_CELLS);
    let cell = (size / cells).max(Vec2::splat(f32::MIN_POSITIVE));
    let columns = cells as usize;
    let mut grid: Vec<Vec<u32>> = vec![Vec::new(); columns * columns];
    let place = |p: Vec2| ((p - min) / cell).clamp(Vec2::ZERO, Vec2::splat(cells - 1.0)).as_usizevec2();
    for (i, triangle) in triangles.iter().enumerate() {
        let [a, b, c] = *triangle;
        let (from, to) = (place(a.min(b).min(c)), place(a.max(b).max(c)));
        for y in from.y..=to.y {
            for x in from.x..=to.x {
                let known = &mut grid[y * columns + x];
                if known.iter().any(|&j| cover(triangle, &triangles[j as usize], limit)) {
                    return false;
                }
                known.push(i as u32);
            }
        }
    }
    true
}

/// Both run counterclockwise. Two such triangles are apart when one of their sides
/// separates them.
fn cover(a: &[Vec2; 3], b: &[Vec2; 3], limit: f32) -> bool {
    let separates = |one: &[Vec2; 3], other: &[Vec2; 3]| {
        (0..3).any(|i| {
            let (p, q) = (one[i], one[(i + 1) % 3]);
            let inwards = (q - p).perp().normalize_or_zero();
            other.iter().all(|&r| (r - p).dot(inwards) <= limit)
        })
    };
    !separates(a, b) && !separates(b, a)
}
