//! Solid letters from their outlines.

use crate::holes::fill;
use crate::mesh::Mesh;
use crate::triangulate::signed_area;
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Points of a whole text.
const MOST_POINTS: usize = 50_000;
/// Points of one letter or one part of it, together with its holes.
const MOST_IN_PIECE: usize = 1500;

/// Outlines of a written text, where capital letters are 1 high.
///
/// They are kept with the text, because the font may be missing on another computer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Letters {
    /// Text, font and detail that the outlines were made for.
    pub made_for: Option<(String, String, u32)>,
    pub outlines: Vec<Vec<Vec2>>,
}

impl Letters {
    /// Refuses outlines that would take too long to fill.
    pub fn check(&self) -> Result<(), String> {
        let is_large = |piece: &Vec<Vec<Vec2>>| piece.iter().map(Vec::len).sum::<usize>() > MOST_IN_PIECE;
        let count: usize = self.outlines.iter().map(Vec::len).sum();
        if count > MOST_POINTS || pieces(&self.outlines).iter().any(is_large) {
            return Err("this font is too detailed for solid letters; try a lower detail".into());
        }
        Ok(())
    }

    /// Whether they are only an example, which files do not need.
    pub fn is_example(&self) -> bool {
        self.made_for.is_none()
    }
}

impl Default for Letters {
    /// "ABC", for pictures of the shape.
    fn default() -> Self {
        const A: [&[[f32; 2]]; 2] = [
            &[[0.0, 0.0], [0.2, 0.0], [0.26, 0.2], [0.54, 0.2], [0.6, 0.0], [0.8, 0.0], [0.5, 1.0], [0.3, 1.0]],
            &[[0.31, 0.37], [0.4, 0.7], [0.49, 0.37]],
        ];
        const B: [&[[f32; 2]]; 3] = [
            &[
                [0.9, 0.0],
                [1.4, 0.0],
                [1.6, 0.15],
                [1.6, 0.4],
                [1.5, 0.52],
                [1.58, 0.62],
                [1.58, 0.85],
                [1.4, 1.0],
                [0.9, 1.0],
            ],
            &[[1.1, 0.18], [1.1, 0.42], [1.35, 0.42], [1.4, 0.36], [1.4, 0.24], [1.35, 0.18]],
            &[[1.1, 0.6], [1.1, 0.82], [1.33, 0.82], [1.38, 0.76], [1.38, 0.66], [1.33, 0.6]],
        ];
        const C: &[[f32; 2]] = &[
            [1.9, 0.0],
            [2.25, 0.0],
            [2.4, 0.15],
            [2.4, 0.32],
            [2.2, 0.32],
            [2.2, 0.25],
            [2.14, 0.18],
            [1.96, 0.18],
            [1.9, 0.26],
            [1.9, 0.74],
            [1.96, 0.82],
            [2.14, 0.82],
            [2.2, 0.75],
            [2.2, 0.68],
            [2.4, 0.68],
            [2.4, 0.85],
            [2.25, 1.0],
            [1.9, 1.0],
            [1.7, 0.8],
            [1.7, 0.2],
        ];
        let outlines = A.into_iter().chain(B).chain([C]);
        Self { made_for: None, outlines: outlines.map(|o| o.iter().copied().map(Vec2::from).collect()).collect() }
    }
}

/// Smaller steps than this part of a capital letter cannot be seen.
const FINE: f32 = 0.002;

/// Leaves out points that do not change the outline.
fn clean(outline: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = outline.iter().copied().filter(|p| p.is_finite()).collect();
    out.dedup_by(|a, b| a.distance(*b) < FINE);
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) < FINE {
        out.pop();
    }
    let mut i = 0;
    while out.len() > 3 && i < out.len() {
        let n = out.len();
        let (before, after) = (out[(i + n - 1) % n], out[(i + 1) % n]);
        let along = after - before;
        let is_flat = along.perp_dot(out[i] - before).abs() < FINE * 0.5 * along.length();
        if is_flat && (out[i] - before).dot(after - out[i]) > 0.0 {
            out.remove(i);
        } else {
            i += 1;
        }
    }
    out
}

type Area = (Vec2, Vec2);

fn area(outline: &[Vec2]) -> Area {
    let corner = |f: fn(Vec2, Vec2) -> Vec2| outline.iter().copied().reduce(f).unwrap_or_default();
    (corner(Vec2::min), corner(Vec2::max))
}

fn contains(outline: &[Vec2], p: Vec2) -> bool {
    let n = outline.len();
    let is_crossed = |i: &usize| {
        let (a, b) = (outline[*i], outline[(i + 1) % n]);
        (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
    };
    (0..n).filter(is_crossed).count() % 2 == 1
}

/// Sorts outlines into solid pieces, each with its holes behind it.
fn pieces(outlines: &[Vec<Vec2>]) -> Vec<Vec<Vec<Vec2>>> {
    let mut all: Vec<(f32, Vec<Vec2>)> = outlines.iter().map(|o| clean(o)).map(|o| (signed_area(&o), o)).collect();
    all.retain(|(area, outline)| outline.len() > 2 && area.abs() > FINE * FINE);
    all.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let mut out: Vec<Vec<Vec<Vec2>>> = Vec::new();
    // Piece of every outline, and whether it is a hole of that.
    let mut places: Vec<(usize, bool)> = Vec::new();
    let areas: Vec<Area> = all.iter().map(|(_, outline)| self::area(outline)).collect();
    for (i, (area, outline)) in all.iter().enumerate() {
        let is_near = |&j: &usize| {
            let ((low, high), (other_low, other_high)) = (areas[i], areas[j]);
            low.cmple(other_high).all() && other_low.cmple(high).all()
        };
        let is_in = |other: &[Vec2]| outline.iter().filter(|&&p| contains(other, p)).count() * 2 > outline.len();
        let around = (0..i).rev().filter(is_near).find(|&j| is_in(&all[j].1));
        let hole_of = around.filter(|&j| !places[j].1 && all[j].0 * area < 0.0).map(|j| places[j].0);
        let mut outline = outline.clone();
        if (*area > 0.0) == hole_of.is_some() {
            outline.reverse();
        }
        places.push((hole_of.unwrap_or(out.len()), hole_of.is_some()));
        match hole_of {
            Some(piece) => out[piece].push(outline),
            None => out.push(vec![outline]),
        }
    }
    out
}

pub const FRONT: u16 = 0;
pub const EDGE: u16 = 1;

/// Letters that stand on the ground in the middle and look to +z. `height` is that of a
/// capital letter.
pub fn letters(outlines: &[Vec<Vec2>], height: f32, depth: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let pieces = pieces(outlines);
    let points = || pieces.iter().flatten().flatten().copied();
    let (Some(low), Some(high)) = (points().reduce(Vec2::min), points().reduce(Vec2::max)) else { return mesh };
    let origin = Vec2::new((low.x + high.x) * 0.5, low.y);
    for mut piece in pieces {
        let faces = fill(&piece).unwrap_or_else(|| {
            piece.truncate(1);
            vec![(0..piece[0].len()).collect()]
        });
        let start = mesh.positions.len() as u32;
        let count = piece.iter().map(Vec::len).sum::<usize>() as u32;
        for z in [-0.5, 0.5] {
            let place = |p: &Vec2| ((*p - origin) * height).extend(z * depth);
            mesh.positions.extend(piece.iter().flatten().map(place));
        }
        for face in &faces {
            let corners = face.iter().map(|&i| start + i as u32);
            mesh.push_face(corners.clone().map(|v| v + count).collect::<Vec<_>>(), FRONT);
            mesh.push_face(corners.rev().collect::<Vec<_>>(), FRONT);
        }
        let mut first = start;
        for outline in &piece {
            let n = outline.len() as u32;
            for i in 0..n {
                let (a, b) = (first + i, first + (i + 1) % n);
                mesh.push_face([a, b, b + count, a + count], EDGE);
            }
            first += n;
        }
    }
    mesh
}
