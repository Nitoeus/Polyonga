//! Shadows where surfaces are close to each other, as under a cloudy sky.

use super::progress::{Progress, each_row};
use crate::paint::Canvas;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Rays from every place. Neighbors use other directions, and are mixed afterwards.
const RAYS: usize = 32;
/// Places along each side of the squares whose directions add up.
const PATTERN: usize = 4;
/// Pictures from this size on are looked at in every second pixel only.
const LARGE: usize = 1024;
/// Neighbors that look elsewhere are not mixed.
const BEND: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// From 0 to 1.
    pub strength: f32,
    /// How far a surface throws its shadow, in meters.
    pub distance: f32,
}

/// A place on the surface with the share of its light that is blocked.
#[derive(Clone, Copy)]
struct Place {
    point: Vec3,
    normal: Vec3,
    piece: u32,
    blocked: f32,
}

/// Places in equal steps on the picture.
struct Grid {
    size: [usize; 2],
    step: usize,
    /// Longest way between places that are mixed.
    reach: f32,
    places: Vec<Option<Place>>,
}

impl Shadow {
    /// Share of the light that reaches each pixel. `blocks` tells which triangles throw a shadow.
    pub(super) fn cast(
        &self,
        canvas: &Canvas,
        blocks: impl Fn(usize) -> bool + Sync,
        progress: &Progress,
    ) -> Option<Vec<f32>> {
        let step = if canvas.size[0].max(canvas.size[1]) >= LARGE { 2 } else { 1 };
        let size = canvas.size.map(|s| s.div_ceil(step));
        let mut grid = Grid {
            size,
            step,
            reach: canvas.pixel * (step * PATTERN * 3) as f32,
            places: vec![None; size[0] * size[1]],
        };
        each_row(&mut grid.places, size[0], progress, 0.15..0.8, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let near = |i: usize| {
                    canvas.at(
                        (x * step + i % step).min(canvas.size[0] - 1),
                        (y * step + i / step).min(canvas.size[1] - 1),
                    )
                };
                *out = (0..step * step).find_map(near).map(|(triangle, point)| {
                    let turn = y % PATTERN * PATTERN + x % PATTERN;
                    let blocked = self.blocked(canvas, &blocks, point, triangle.normal, turn);
                    Place { point, normal: triangle.normal, piece: triangle.piece, blocked }
                });
            }
        })?;

        let mut smooth = grid.places.clone();
        each_row(&mut smooth, size[0], progress, 0.8..0.85, |y, row| {
            for (x, place) in row.iter_mut().enumerate() {
                if let Some(place) = place {
                    place.blocked = grid.around(place, x, y).unwrap_or(place.blocked);
                }
            }
        })?;
        grid.places = smooth;

        let mut out = vec![1.0; canvas.size[0] * canvas.size[1]];
        each_row(&mut out, canvas.size[0], progress, 0.85..0.9, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let Some((triangle, point)) = canvas.at(x, y) else { continue };
                let place = Place { point, normal: triangle.normal, piece: triangle.piece, blocked: 0.0 };
                let blocked = grid
                    .between(&place, x, y)
                    .unwrap_or_else(|| self.blocked(canvas, &blocks, point, triangle.normal, 0));
                *out = 1.0 - blocked * self.strength;
            }
        })?;
        Some(out)
    }

    /// Share of the sky above a place that is hidden. Surfaces far away hide less of it.
    fn blocked(&self, canvas: &Canvas, blocks: &impl Fn(usize) -> bool, point: Vec3, normal: Vec3, turn: usize) -> f32 {
        if normal == Vec3::ZERO || self.distance <= 0.0 {
            return 0.0;
        }
        const GOLDEN: f32 = 2.399_963_2;
        let turn = (turn as f32 + 0.5) / (PATTERN * PATTERN) as f32;
        let (u, v) = normal.any_orthonormal_pair();
        // Keeps rays from hitting the surface they start on.
        let start = point + normal * (canvas.tree.size() * 1e-4).max(self.distance * 1e-3);
        let sum: f32 = (0..RAYS)
            .map(|i| {
                let part = (i as f32 + turn) / RAYS as f32;
                let (sin, cos) = (i as f32 * GOLDEN + turn * TAU).sin_cos();
                let side = part.sqrt();
                let way = (u * cos + v * sin) * side + normal * (1.0 - part).sqrt();
                canvas
                    .tree
                    .hit_within(start, way, self.distance, blocks)
                    .map_or(0.0, |(t, _)| 1.0 - (t / self.distance).powi(2))
            })
            .sum();
        sum / RAYS as f32
    }
}

impl Grid {
    /// The place in a column and row, when it belongs to the same surface as another one.
    fn neighbor(&self, of: &Place, x: isize, y: isize) -> Option<&Place> {
        let is_inside = x >= 0 && y >= 0 && (x as usize) < self.size[0] && (y as usize) < self.size[1];
        let place = is_inside.then(|| self.places[y as usize * self.size[0] + x as usize].as_ref()).flatten()?;
        let is_same = place.piece == of.piece
            && place.normal.dot(of.normal) > BEND
            && place.point.distance_squared(of.point) < self.reach * self.reach;
        is_same.then_some(place)
    }

    /// Average of a square, in which every direction appears once.
    fn around(&self, of: &Place, x: usize, y: usize) -> Option<f32> {
        let half = (PATTERN / 2) as isize;
        let (mut sum, mut count) = (0.0, 0.0);
        for dy in -half..half {
            for dx in -half..half {
                if let Some(place) = self.neighbor(of, x as isize + dx, y as isize + dy) {
                    sum += place.blocked;
                    count += 1.0;
                }
            }
        }
        (count > 0.0).then_some(sum / count)
    }

    /// Value for a pixel between the four closest places.
    fn between(&self, of: &Place, x: usize, y: usize) -> Option<f32> {
        let at = Vec2::new(x as f32, y as f32) / self.step as f32;
        let low = at.floor();
        let part = at - low;
        let (mut sum, mut weights) = (0.0, 0.0);
        for (dx, wx) in [(0, 1.0 - part.x), (1, part.x)] {
            for (dy, wy) in [(0, 1.0 - part.y), (1, part.y)] {
                // Never quite zero, for pixels whose only fitting place is a little away.
                let weight = wx * wy + 1e-3;
                if let Some(place) = self.neighbor(of, low.x as isize + dx, low.y as isize + dy) {
                    sum += place.blocked * weight;
                    weights += weight;
                }
            }
        }
        (weights > 0.0).then_some(sum / weights)
    }
}
