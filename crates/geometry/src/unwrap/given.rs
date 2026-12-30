//! Layouts that were made by another program.

use super::Uvs;
use crate::Mesh;
use crate::sharp::edge_key;
use glam::Vec2;
use std::collections::HashMap;

/// How far a place may be outside of the picture, which rounding does.
const OUTSIDE: f32 = 1e-3;

impl Uvs {
    /// Uses the places that another program chose for all corners, one face after the other.
    /// Pictures repeat, so every piece can move by whole pictures until it begins on the
    /// first one. `None` when the places do not fit to the mesh.
    pub fn given(mesh: &Mesh, mut corners: Vec<Vec2>) -> Option<Self> {
        let mut starts = Vec::with_capacity(mesh.faces.len());
        let mut end = 0;
        for face in &mesh.faces {
            starts.push(end);
            end += face.verts.len();
        }
        if end != corners.len() || corners.iter().any(|c| !c.is_finite()) {
            return None;
        }
        let (piece_of, pieces) = find_pieces(mesh, &corners, &starts);
        let mut low = vec![Vec2::INFINITY; pieces];
        let owners: Vec<usize> =
            mesh.faces.iter().zip(&piece_of).flat_map(|(f, &p)| f.verts.iter().map(move |_| p as usize)).collect();
        for (corner, &piece) in corners.iter().zip(&owners) {
            low[piece] = low[piece].min(*corner);
        }
        for (corner, &piece) in corners.iter_mut().zip(&owners) {
            *corner -= (low[piece] + OUTSIDE).floor();
        }
        let stretch = vec![1.0; mesh.faces.len()];
        Some(Self { corners, starts, piece_of, stretch, pieces, overlaps: 0 })
    }

    /// Whether the picture has to repeat to cover everything. Such a surface has places
    /// that share their pixels, so it cannot be painted.
    pub fn leaves_page(&self) -> bool {
        self.corners.iter().any(|c| c.min_element() < -OUTSIDE || c.max_element() > 1.0 + OUTSIDE)
    }
}

/// An edge and the places of its two ends on the picture, as bits.
type Seam = ((u32, u32), [[u32; 2]; 2]);

/// Faces belong together when they meet at the same places of the picture.
fn find_pieces(mesh: &Mesh, corners: &[Vec2], starts: &[usize]) -> (Vec<u32>, usize) {
    let mut above: Vec<usize> = (0..mesh.faces.len()).collect();
    let mut known: HashMap<Seam, usize> = HashMap::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        let count = face.verts.len();
        for i in 0..count {
            let j = (i + 1) % count;
            let (a, b) = (face.verts[i], face.verts[j]);
            let place = |i: usize| (corners[starts[f] + i] + Vec2::ZERO).to_array().map(f32::to_bits);
            let ends = if a < b { [place(i), place(j)] } else { [place(j), place(i)] };
            let other = *known.entry((edge_key(a, b), ends)).or_insert(f);
            let (one, other) = (first(&mut above, f), first(&mut above, other));
            above[one.max(other)] = one.min(other);
        }
    }
    let mut numbers: HashMap<usize, u32> = HashMap::new();
    let mut piece_of = Vec::with_capacity(above.len());
    for f in 0..mesh.faces.len() {
        let next = numbers.len() as u32;
        piece_of.push(*numbers.entry(first(&mut above, f)).or_insert(next));
    }
    (piece_of, numbers.len())
}

/// The first face of the piece that a face belongs to so far.
fn first(above: &mut [usize], mut face: usize) -> usize {
    while above[face] != face {
        above[face] = above[above[face]];
        face = above[face];
    }
    face
}
