//! Two ways to make faces flat: rolling them out exactly, or pressing them down.

use super::charts::Piece;
use super::overlap::is_clean;
use super::surface::{Axes, Surface};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, VecDeque};

/// Largest part of the inner edges that may open when a surface is rolled out.
const MAX_OPEN: f32 = 0.2;
/// Rounds that spread the distortion evenly.
const ROUNDS: usize = 80;

/// Turns each face around the edge to its neighbor until all of them lie in one plane.
/// `None` when that would tear the surface apart, as it does with a ball.
pub fn unfold(surface: &Surface, faces: &[usize]) -> Option<Piece> {
    let first = *faces.iter().max_by(|a, b| surface.areas[**a].total_cmp(&surface.areas[**b]))?;
    // Place of each face in the list.
    let index: HashMap<usize, usize> = faces.iter().enumerate().map(|(i, &f)| (f, i)).collect();
    let mut flat: Vec<Vec<Vec2>> = vec![Vec::new(); faces.len()];
    flat[index[&first]] = surface.flat(first);
    let mut waiting = VecDeque::from([first]);
    while let Some(face) = waiting.pop_front() {
        for link in &surface.links[face] {
            let Some(&to) = index.get(&link.face).filter(|&&i| flat[i].is_empty()) else { continue };
            let own = &flat[index[&face]];
            let (start, end) = (own[link.own], own[(link.own + 1) % own.len()]);
            let mut other = surface.flat(link.face);
            let (from, along) = (other[link.other], other[(link.other + 1) % other.len()] - other[link.other]);
            // The neighbor runs from the end of the edge to its start.
            let Some(turn) = along.conjugate().rotate(start - end).try_normalize() else { continue };
            other.iter_mut().for_each(|p| *p = turn.rotate(*p - from) + end);
            flat[to] = other;
            waiting.push_back(link.face);
        }
    }
    if flat.iter().any(Vec::is_empty) {
        return None;
    }
    let (mut open, mut total) = (0.0, 0.0);
    for (i, &face) in faces.iter().enumerate() {
        for link in surface.links[face].iter().filter(|l| l.face > face) {
            let Some(&other) = index.get(&link.face) else { continue };
            let (a, b) = (&flat[i], &flat[other]);
            let start = a[link.own].distance(b[(link.other + 1) % b.len()]);
            let end = a[(link.own + 1) % a.len()].distance(b[link.other]);
            total += link.length;
            if start.max(end) > link.length * 0.01 {
                open += link.length;
            }
        }
    }
    (open <= total * MAX_OPEN).then(|| Piece::new(surface, faces.to_vec(), flat.concat()))
}

trait Conjugate {
    fn conjugate(self) -> Self;
}

impl Conjugate for Vec2 {
    /// Turning by this undoes turning by the vector.
    fn conjugate(self) -> Self {
        Vec2::new(self.x, -self.y)
    }
}

/// Looks at the faces from their common front and then evens out the distortion. `None`
/// when they cover each other from there.
pub fn press(surface: &Surface, faces: &[usize]) -> Option<Piece> {
    let axis: Vec3 = faces.iter().map(|&f| surface.normals[f] * surface.areas[f]).sum();
    let axes = Axes::facing(axis);
    let mut index: HashMap<u32, usize> = HashMap::new();
    let mut points = Vec::new();
    let mut corners = Vec::new();
    for &v in faces.iter().flat_map(|&f| &surface.mesh.faces[f].verts) {
        corners.push(*index.entry(v).or_insert_with(|| {
            points.push(axes.project(surface.mesh.positions[v as usize]));
            points.len() - 1
        }));
    }
    let piece = |points: &[Vec2]| Piece::new(surface, faces.to_vec(), corners.iter().map(|&i| points[i]).collect());
    let axis = axis.normalize_or_zero();
    let pressed = piece(&points);
    let height = |v: &u32| surface.mesh.positions[*v as usize].dot(axis);
    let heights = faces.iter().flat_map(|&f| &surface.mesh.faces[f].verts).map(height);
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), h| (low.min(h), high.max(h)));
    let (min, max) = pressed.bounds();
    if high - low <= (max - min).max_element() * 0.001 {
        return is_clean(surface, &pressed).then_some(pressed);
    }
    let even = piece(&relax(surface, faces, &corners, points));
    [even, pressed].into_iter().find(|p| is_clean(surface, p))
}

/// Rolls out a single face that is not flat, one triangle after the other.
pub fn roll(surface: &Surface, face: usize) -> Option<Piece> {
    let mut waiting = surface.triangles[face].clone();
    let point = |k: usize| surface.point(face, k);
    let mut flat: Vec<Option<Vec2>> = vec![None; surface.mesh.faces[face].verts.len()];
    let [a, b, _] = *waiting.first()?;
    flat[a] = Some(Vec2::ZERO);
    flat[b] = Some(Vec2::X * point(a).distance(point(b)));
    while !waiting.is_empty() {
        // A triangle with two known corners has only one place for its third.
        let turns = |t: &[usize; 3]| {
            let [a, b, c] = *t;
            [[a, b, c], [b, c, a], [c, a, b]].into_iter().find(|t| flat[t[0]].is_some() && flat[t[1]].is_some())
        };
        let (i, [a, b, c]) = waiting.iter().enumerate().find_map(|(i, t)| Some((i, turns(t)?)))?;
        waiting.swap_remove(i);
        if flat[c].is_none() {
            let (start, end) = (flat[a]?, flat[b]?);
            let (along, up) = (point(b) - point(a), point(c) - point(a));
            let length = along.length().max(f32::MIN_POSITIVE);
            let place = Vec2::new(up.dot(along), up.cross(along).length()) / length;
            flat[c] = Some(start + (end - start).normalize_or(Vec2::X).rotate(place));
        }
    }
    let piece = Piece::new(surface, vec![face], flat.into_iter().map(|p| p.unwrap_or_default()).collect());
    is_clean(surface, &piece).then_some(piece)
}

/// Moves the points until every triangle is as close to its real shape as its neighbors
/// allow.
fn relax(surface: &Surface, faces: &[usize], corners: &[usize], mut points: Vec<Vec2>) -> Vec<Vec2> {
    let mut triangles: Vec<([usize; 3], [Vec2; 3], [f32; 3])> = Vec::new();
    let mut start = 0;
    for &face in faces {
        for &triangle in &surface.triangles[face] {
            let [a, b, c] = triangle.map(|k| surface.point(face, k));
            let normal = (b - a).cross(c - a);
            if normal.length() > surface.areas[face] * 1e-4 {
                let axes = Axes::facing(normal);
                let real = [Vec2::ZERO, axes.project(b - a), axes.project(c - a)];
                // Edges across from a small angle count more.
                let weight = |i: usize| {
                    let (p, q) = (real[(i + 1) % 3] - real[i], real[(i + 2) % 3] - real[i]);
                    (p.dot(q) / p.perp_dot(q).abs().max(1e-12)).clamp(0.05, 10.0)
                };
                triangles.push((triangle.map(|k| corners[start + k]), real, [weight(2), weight(0), weight(1)]));
            }
        }
        start += surface.mesh.faces[face].verts.len();
    }
    let mut sums = vec![(Vec2::ZERO, 0.0); points.len()];
    let mut last = points.clone();
    for round in 0..ROUNDS {
        sums.fill((Vec2::ZERO, 0.0));
        for (ids, real, weights) in &triangles {
            let edges = [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (i, j, real[j] - real[i]));
            // Best rotation of the real triangle onto the flat one.
            let turn = edges
                .iter()
                .zip(weights)
                .map(|(&(i, j, edge), &w)| edge.conjugate().rotate(points[ids[j]] - points[ids[i]]) * w);
            let Some(turn) = turn.sum::<Vec2>().try_normalize() else { continue };
            for (&(i, j, edge), &w) in edges.iter().zip(weights) {
                let edge = turn.rotate(edge);
                let (a, b) = (ids[i], ids[j]);
                sums[a] = (sums[a].0 + (points[b] - edge) * w, sums[a].1 + w);
                sums[b] = (sums[b].0 + (points[a] + edge) * w, sums[b].1 + w);
            }
        }
        // Points go on in the direction of the last round, which reaches the middle of large
        // pieces sooner, and come to rest at the end.
        let drive = if round < ROUNDS * 4 / 5 { 0.92 } else { 0.0 };
        for ((point, last), (sum, weight)) in points.iter_mut().zip(&mut last).zip(&sums) {
            if *weight > 0.0 {
                let next = point.lerp(*sum / *weight, 0.8) + (*point - *last) * drive;
                *last = std::mem::replace(point, next);
            }
        }
    }
    points
}
