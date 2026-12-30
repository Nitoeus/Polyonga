//! Decides where the surface is cut.

use super::MAX_STRETCH;
use super::flatten::{press, roll, unfold};
use super::overlap::is_clean;
use super::surface::{Axes, Surface};
use glam::{Mat2, Vec2, Vec3};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet, VecDeque};

/// Faces that lie flat next to each other, in the units of the mesh.
pub struct Piece {
    pub faces: Vec<usize>,
    /// Corners of all faces, one face after the other.
    pub corners: Vec<Vec2>,
    sizes: Vec<usize>,
}

impl Piece {
    pub fn new(surface: &Surface, faces: Vec<usize>, corners: Vec<Vec2>) -> Self {
        let sizes = faces.iter().map(|&f| surface.mesh.faces[f].verts.len()).collect();
        Self { faces, corners, sizes }
    }

    /// Each face with its corners.
    pub fn faces(&self) -> impl Iterator<Item = (usize, &[Vec2])> {
        let mut start = 0;
        self.faces.iter().zip(&self.sizes).map(move |(&face, &size)| {
            start += size;
            (face, &self.corners[start - size..start])
        })
    }

    pub fn bounds(&self) -> (Vec2, Vec2) {
        let first = self.corners.first().copied().unwrap_or_default();
        self.corners.iter().fold((first, first), |(min, max), &c| (min.min(c), max.max(c)))
    }

    /// Turns the piece so that up on the model is up on the picture. What lies flat is seen
    /// from above with its back at the top.
    pub fn stand_up(&mut self, surface: &Surface) {
        let mut slopes = [Vec2::ZERO; 2];
        let mut area = 0.0;
        for (face, uvs) in self.faces() {
            for &[a, b, c] in &surface.triangles[face] {
                let (u, v) = (uvs[b] - uvs[a], uvs[c] - uvs[a]);
                let (p, q) =
                    (surface.point(face, b) - surface.point(face, a), surface.point(face, c) - surface.point(face, a));
                // Direction on the picture in which a height grows, times the area.
                let slope = |p: f32, q: f32| Vec2::new(p * v.y - q * u.y, q * u.x - p * v.x);
                slopes[0] += slope(p.y, q.y);
                slopes[1] += slope(-p.z, -q.z);
                area += u.perp_dot(v).abs();
            }
        }
        let up = if slopes[0].length() > area * 0.1 { slopes[0] } else { slopes[1] };
        if let Some(up) = up.try_normalize() {
            let turn = Mat2::from_cols(Vec2::new(up.y, up.x), Vec2::new(-up.x, up.y));
            self.corners.iter_mut().for_each(|c| *c = turn * *c);
        }
    }

    /// Writes down how much each face is distorted.
    pub fn measure(&self, surface: &Surface, stretch: &mut [f32]) {
        for (face, uvs) in self.faces() {
            let least = surface.areas[face] * 1e-4;
            for &[a, b, c] in &surface.triangles[face] {
                let (p, q) =
                    (surface.point(face, b) - surface.point(face, a), surface.point(face, c) - surface.point(face, a));
                let normal = p.cross(q);
                if normal.length() * 0.5 <= least {
                    continue;
                }
                let axes = Axes::facing(normal);
                let real = Mat2::from_cols(axes.project(p), axes.project(q));
                let map = Mat2::from_cols(uvs[b] - uvs[a], uvs[c] - uvs[a]) * real.inverse();
                let [[x, y], [z, w]] = map.to_cols_array_2d();
                // Longest and shortest that a length of 1 can become.
                let (sum, difference) = (Vec2::new(x + w, y - z).length(), Vec2::new(x - w, y + z).length());
                let (long, short) = ((sum + difference) * 0.5, (sum - difference).abs() * 0.5);
                let worst = long.max(1.0 / short.max(1.0 / MAX_STRETCH)).min(MAX_STRETCH);
                stretch[face] = stretch[face].max(worst);
            }
        }
    }
}

/// All pieces, and how many of them cover themselves.
pub fn cut(surface: &Surface, angle: f32) -> (Vec<Piece>, usize) {
    let limit = (angle + 0.1).clamp(1.0, 85.0).to_radians().cos();
    let mut pieces = Vec::new();
    let mut overlaps = 0;
    for part in connected(surface, limit) {
        // What is bent in one direction only can be rolled out as it is.
        if let Some(piece) = unfold(surface, &part).filter(|p| is_clean(surface, p)) {
            pieces.push(piece);
            continue;
        }
        let mut waiting = similar(surface, &part, limit);
        while let Some(faces) = waiting.pop() {
            if let Some(piece) = press(surface, &faces) {
                pieces.push(piece);
            } else if let [face] = faces[..] {
                // Nothing helps a face that crosses itself.
                let piece = roll(surface, face).unwrap_or_else(|| {
                    overlaps += 1;
                    Piece::new(surface, vec![face], surface.flat(face))
                });
                pieces.push(piece);
            } else {
                waiting.extend(halves(surface, &faces));
            }
        }
    }
    (pieces, overlaps)
}

/// Groups of all faces that no sharp edge separates.
fn connected(surface: &Surface, limit: f32) -> Vec<Vec<usize>> {
    let mut open = vec![true; surface.mesh.faces.len()];
    let mut out = Vec::new();
    for first in 0..open.len() {
        if !std::mem::take(&mut open[first]) {
            continue;
        }
        let mut group = vec![first];
        let mut next = 0;
        while let Some(&face) = group.get(next) {
            next += 1;
            for link in &surface.links[face] {
                if link.bend >= limit && std::mem::take(&mut open[link.face]) {
                    group.push(link.face);
                }
            }
        }
        out.push(group);
    }
    out
}

/// Groups of faces that look in about the same direction. The largest faces come first.
fn similar(surface: &Surface, faces: &[usize], limit: f32) -> Vec<Vec<usize>> {
    let mut open: HashSet<usize> = faces.iter().copied().collect();
    let mut order = faces.to_vec();
    order.sort_by(|a, b| surface.areas[*b].total_cmp(&surface.areas[*a]));
    let mut out = Vec::new();
    for seed in order {
        if !open.contains(&seed) {
            continue;
        }
        let mut group = Vec::new();
        let mut sum = Vec3::ZERO;
        let mut waiting = BinaryHeap::from([(Reverse(0), seed)]);
        while let Some((_, face)) = waiting.pop() {
            let normal = surface.normals[face];
            let axis = (sum + normal * surface.areas[face]).normalize_or(normal);
            let fits = normal == Vec3::ZERO || axis.dot(normal) >= limit;
            if !open.contains(&face) || !fits {
                continue;
            }
            open.remove(&face);
            group.push(face);
            sum += normal * surface.areas[face];
            for link in surface.links[face].iter().filter(|l| l.bend >= limit && open.contains(&l.face)) {
                // The straightest faces join first, which keeps the piece round.
                let bend = 1.0 - axis.dot(surface.normals[link.face]);
                waiting.push((Reverse((bend * 1e6) as u32), link.face));
            }
        }
        out.push(group);
    }
    out
}

/// Cuts a group across its longer direction.
fn halves(surface: &Surface, faces: &[usize]) -> Vec<Vec<usize>> {
    let far = walk(surface, faces, faces[0]).last().copied().unwrap_or(faces[0]);
    let order = walk(surface, faces, far);
    if order.len() < faces.len() {
        // Already in several parts that only touch at sharp edges or points.
        let first: HashSet<usize> = order.iter().copied().collect();
        return vec![order, faces.iter().copied().filter(|f| !first.contains(f)).collect()];
    }
    let (near, rest) = order.split_at(order.len() / 2);
    vec![near.to_vec(), rest.to_vec()]
}

/// Faces that can be reached from the first one, the closest ones first.
fn walk(surface: &Surface, faces: &[usize], first: usize) -> Vec<usize> {
    let mut open: HashSet<usize> = faces.iter().copied().collect();
    open.remove(&first);
    let mut order = Vec::with_capacity(faces.len());
    let mut waiting = VecDeque::from([first]);
    while let Some(face) = waiting.pop_front() {
        order.push(face);
        for link in &surface.links[face] {
            if open.remove(&link.face) {
                waiting.push_back(link.face);
            }
        }
    }
    order
}
