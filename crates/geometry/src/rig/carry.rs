//! Moves weights to a surface with other faces, and mixes those of several points.

use super::weights::{Influences, Weights, normalize, single};
use crate::Mesh;
use crate::bvh::Bvh;
use crate::follow::{Source, merged};
use crate::triangulate::triangulate;
use glam::Vec3;

/// Shares below this are left out of painted weights.
pub(super) const TINY: f32 = 0.002;

/// Adds up the shares of several points, each with its part.
pub(super) fn mix<'a>(points: impl IntoIterator<Item = (&'a Influences, f32)>) -> Influences {
    let mut sum: Vec<(u16, f32)> = Vec::with_capacity(8);
    for (shares, part) in points {
        for &(bone, share) in shares.iter().filter(|s| s.1 > 0.0) {
            match sum.iter_mut().find(|s| s.0 == bone) {
                Some(known) => known.1 += share * part,
                None => sum.push((bone, share * part)),
            }
        }
    }
    sum.retain(|s| s.1 > 0.0);
    if sum.is_empty() { single(0) } else { normalize(sum, TINY) }
}

/// Smaller triangles have no area that could be measured.
const LEAST_SIZE: f32 = 1e-24;

pub(crate) fn is_flat([a, b, c]: [Vec3; 3]) -> bool {
    (b - a).cross(c - a).length_squared() < LEAST_SIZE
}

/// Shares of the corners of a triangle at a place in it.
pub(crate) fn inside([a, b, c]: [Vec3; 3], point: Vec3) -> [f32; 3] {
    let normal = (b - a).cross(c - a);
    let size = normal.length_squared();
    if size < LEAST_SIZE {
        return [1.0, 0.0, 0.0];
    }
    let v = (c - a).cross(a - point).dot(normal) / size;
    let w = (a - b).cross(b - point).dot(normal) / size;
    // Seen from the sides that lie opposite of the corners b and c.
    [1.0 - v - w, v, w]
}

/// A place on a face as shares of three of its corners, which stay right when the face moves.
pub fn corners_at(mesh: &Mesh, face: usize, point: Vec3) -> Option<[(u32, f32); 3]> {
    let shares = |corners: [u32; 3]| (corners, inside(corners.map(|v| mesh.positions[v as usize]), point));
    let depth = |shares: &[f32; 3]| shares.iter().copied().fold(f32::INFINITY, f32::min);
    let all = triangulate(mesh, &mesh.faces.get(face)?.verts).into_iter().map(shares);
    let (corners, shares) = all.max_by(|a, b| depth(&a.1).total_cmp(&depth(&b.1)))?;
    let shares = shares.map(|s| s.max(0.0));
    let sum: f32 = shares.iter().sum();
    Some(std::array::from_fn(|i| (corners[i], shares[i] / sum)))
}

/// Weights of another surface, taken from the closest places of the old one.
pub fn carry(old: &Mesh, weights: &Weights, new: &Mesh) -> Weights {
    let tree = Bvh::new(old);
    let mut guess = None;
    let one = |&point: &Vec3| {
        let Some(near) = tree.nearest(point, guess, |_| 0.0) else { return single(0) };
        guess = Some(near.slot);
        let (verts, corners) = tree.triangle(near.slot);
        let shares = inside(corners, near.point).map(|s| s.max(0.0));
        mix(verts.iter().zip(shares).map(|(&v, share)| (&weights.0[v as usize], share)))
    };
    Weights(new.positions.iter().map(one).collect())
}

/// The same for a mesh whose points were merged. `into` tells which new point every old one is
/// a part of, so that parts that touch each other keep their own bones.
pub fn carry_merged(old: &Mesh, weights: &Weights, new: &Mesh, into: &[u32]) -> Weights {
    let one = |source: Source| mix(source.iter().map(|&(v, share)| (&weights.0[v], share)));
    Weights(merged(old, new, into).into_iter().map(one).collect())
}
