//! Takes a layout over to a surface with fewer faces.

use super::Uvs;
use crate::Mesh;
use crate::bvh::Bvh;
use crate::rig::corners_at;
use crate::sharp::edge_key;
use glam::Vec2;
use std::collections::{HashMap, HashSet};

/// Part of the way to the middle of a face where its corners look for their place. Tells
/// both sides of a cut apart.
const INWARD: f32 = 0.01;
/// Places on the picture that are closer than this are the same.
const SAME: f32 = 4e-3;

impl Uvs {
    /// Edges whose sides lie at different places of the picture.
    pub fn cuts(&self, mesh: &Mesh) -> HashSet<(u32, u32)> {
        let mut first: HashMap<(u32, u32), [Vec2; 2]> = HashMap::new();
        let mut out = HashSet::new();
        for (i, face) in mesh.faces.iter().enumerate() {
            for (a, b) in face.edges() {
                let edge = edge_key(a, b);
                let ends = [self.at(mesh, i, edge.0), self.at(mesh, i, edge.1)];
                let known = first.entry(edge).or_insert(ends);
                if (0..2).any(|k| known[k].distance_squared(ends[k]) > 1e-10) {
                    out.insert(edge);
                }
            }
        }
        out
    }

    /// The layout of `new`, which was made of `old` by leaving out points. `piece_of` names
    /// the piece that every new face belongs to.
    pub fn carry(&self, old: &Mesh, new: &Mesh, piece_of: Vec<u32>) -> Self {
        let tree = Bvh::new(old);
        let mut known: HashMap<(u32, u32), Vec<Vec2>> = HashMap::new();
        let mut guess = None;
        let mut corners = Vec::new();
        for (i, (face, &piece)) in new.faces.iter().zip(&piece_of).enumerate() {
            let middle = new.face_center(i);
            for &v in &face.verts {
                let point = new.positions[v as usize].lerp(middle, INWARD);
                let elsewhere = |face: usize| if self.piece_of[face] == piece { 0.0 } else { f32::INFINITY };
                let near = tree.nearest(point, guess, elsewhere);
                let place = near.and_then(|near| {
                    guess = Some(near.slot);
                    let shares = corners_at(old, near.face, near.point)?;
                    Some(shares.iter().map(|&(v, share)| self.at(old, near.face, v) * share).sum::<Vec2>())
                });
                let place = place.unwrap_or_default();
                // Faces that touch share their places.
                let places = known.entry((v, piece)).or_default();
                corners.push(places.iter().copied().find(|p| p.distance(place) < SAME).unwrap_or_else(|| {
                    places.push(place);
                    place
                }));
            }
        }
        let mut starts = Vec::with_capacity(new.faces.len());
        let mut end = 0;
        for face in &new.faces {
            starts.push(end);
            end += face.verts.len();
        }
        let stretch = vec![1.0; new.faces.len()];
        Self { corners, starts, piece_of, stretch, pieces: self.pieces, overlaps: self.overlaps }
    }
}
