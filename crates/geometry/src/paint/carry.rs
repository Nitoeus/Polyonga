//! Moves a painted picture to a surface that was cut and laid flat in another way.

use super::blend::{Pixel, pixel, weighted};
use super::canvas::Canvas;
use glam::{Vec2, Vec4};

/// How much a face that looks elsewhere counts as farther away, as a part of the size of
/// the model. Keeps paint on its own side of thin walls.
const TURN: f32 = 0.02;
/// More threads would slow down everything else on the computer.
const MAX_THREADS: usize = 6;

/// Every pixel of the new picture gets the color of the closest place of the old surface.
pub fn carry(old: &Canvas, pixels: &[Pixel], new: &Canvas) -> Vec<Pixel> {
    let [width, height] = new.size;
    let mut out = vec![[0; 4]; width * height];
    if old.triangles.is_empty() || pixels.iter().all(|p| p[3] == 0) {
        return out;
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2)).min(MAX_THREADS);
    let rows = height.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (i, part) in out.chunks_mut(rows * width).enumerate() {
            scope.spawn(move || fill(old, pixels, new, part, i * rows));
        }
    });
    out
}

fn fill(old: &Canvas, pixels: &[Pixel], new: &Canvas, out: &mut [Pixel], top: usize) {
    let turn = (old.tree.size() * TURN).powi(2);
    // Neighboring pixels mostly come from the same triangle.
    let mut guess = None;
    for (i, out) in out.iter_mut().enumerate() {
        let Some((triangle, place)) = new.at(i % new.size[0], top + i / new.size[0]) else { continue };
        let extra = |face: usize| (1.0 - triangle.normal.dot(old.triangles[face].normal)).max(0.0) * turn;
        let Some(near) = old.tree.nearest(place, guess, extra) else { continue };
        guess = Some(near.slot);
        *out = pixel(sample(pixels, old.size, old.triangles[near.face].pixel(near.point)));
    }
}

/// Color between the middles of four pixels.
fn sample(pixels: &[Pixel], size: [usize; 2], at: Vec2) -> Vec4 {
    let page = Vec2::new(size[0] as f32, size[1] as f32);
    // Layouts of other programs can count on a picture that repeats.
    let is_outside = at.min_element() < -1.0 || (at - page).max_element() > 1.0;
    let at = if is_outside { at.rem_euclid(page) } else { at };
    let last = page - 1.0;
    let at = (at - 0.5).clamp(Vec2::ZERO, last);
    let low = at.floor();
    let part = at - low;
    let (x, y) = (low.x as usize, low.y as usize);
    let (right, below) = ((x + 1).min(size[0] - 1), (y + 1).min(size[1] - 1));
    let color = |x: usize, y: usize| weighted(pixels[y * size[0] + x]);
    let row = |y: usize| color(x, y).lerp(color(right, y), part.x);
    row(y).lerp(row(below), part.y)
}
