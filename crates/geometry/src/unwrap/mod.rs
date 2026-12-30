//! Lays the surface of a mesh flat, so that a picture can be put on it.

mod carry;
mod charts;
mod flatten;
mod given;
mod overlap;
mod pack;
mod surface;

use crate::mesh::Mesh;
use charts::Piece;
use glam::{Vec2, Vec3};
use surface::Surface;

/// Stretch that is reported for faces without any area on the picture.
const MAX_STRETCH: f32 = 100.0;

fn area(corners: &[Vec2]) -> f32 {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum::<f32>().abs() / 2.0
}

/// Place on the picture for every corner of every face. (0, 0) is its top left corner and
/// (1, 1) its bottom right one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Uvs {
    corners: Vec<Vec2>,
    /// Index of the first corner of each face.
    starts: Vec<usize>,
    /// Piece that each face belongs to.
    pub piece_of: Vec<u32>,
    /// How much each face is distorted: 1 is exact, 2 is twice as long in one direction.
    pub stretch: Vec<f32>,
    pub pieces: usize,
    /// Pieces that cover themselves, which only broken faces do.
    pub overlaps: usize,
}

impl Uvs {
    /// Cuts where faces meet at more than `angle` degrees. `page` is the size of the
    /// picture and `gap` the space between the pieces, both in pixels. `unit` is the real
    /// length of the mesh along each axis.
    pub fn unwrap(mesh: &Mesh, unit: Vec3, angle: f32, page: Vec2, gap: f32) -> Self {
        let mut mesh = mesh.clone();
        mesh.positions.iter_mut().for_each(|p| *p *= unit);
        let surface = Surface::new(&mesh);
        let (mut pieces, overlaps) = charts::cut(&surface, angle);
        pieces.iter_mut().for_each(|p| p.stand_up(&surface));

        let mut stretch = vec![1.0; mesh.faces.len()];
        for piece in &pieces {
            piece.measure(&surface, &mut stretch);
        }
        // Pixels are square, so on a wide picture everything has to be narrower.
        let narrow = Vec2::new(page.y / page.x, 1.0);
        pieces.iter_mut().flat_map(|p| &mut p.corners).for_each(|c| *c *= narrow);
        let boxes: Vec<(Vec2, Vec2)> = pieces.iter().map(Piece::bounds).collect();
        let sizes: Vec<Vec2> = boxes.iter().map(|(min, max)| *max - *min).collect();
        let (scale, places) = pack::pack(&sizes, gap / page);

        let mut corners = vec![Vec2::ZERO; surface.corner_count()];
        let mut piece_of = vec![0; mesh.faces.len()];
        for (i, piece) in pieces.iter().enumerate() {
            for (face, uvs) in piece.faces() {
                piece_of[face] = i as u32;
                for (k, uv) in uvs.iter().enumerate() {
                    let p = (*uv - boxes[i].0) * scale + places[i];
                    corners[surface.starts[face] + k] = Vec2::new(p.x, 1.0 - p.y);
                }
            }
        }
        Self { corners, starts: surface.starts, piece_of, stretch, pieces: pieces.len(), overlaps }
    }

    /// Uses places on the picture that were found before, for a mesh with the same faces
    /// whose points may have moved. `None` when they do not fit to the mesh.
    pub fn restore(mesh: &Mesh, unit: Vec3, page: Vec2, corners: Vec<Vec2>, piece_of: Vec<u32>) -> Option<Self> {
        let mut mesh = mesh.clone();
        mesh.positions.iter_mut().for_each(|p| *p *= unit);
        let surface = Surface::new(&mesh);
        if corners.len() != surface.corner_count() || piece_of.len() != mesh.faces.len() {
            return None;
        }
        let mut piece =
            Piece::new(&surface, (0..mesh.faces.len()).collect(), corners.iter().map(|c| *c * page).collect());
        // Brought to the size of the mesh, because only the form counts as stretch.
        let flat: f32 = piece.faces().map(|(_, uvs)| area(uvs)).sum();
        let scale = (surface.areas.iter().sum::<f32>() / flat.max(1e-12)).sqrt();
        piece.corners.iter_mut().for_each(|c| *c *= scale);
        let mut stretch = vec![1.0; mesh.faces.len()];
        piece.measure(&surface, &mut stretch);
        let pieces = piece_of.iter().max().map_or(0, |&last| last as usize + 1);
        Some(Self { corners, starts: surface.starts, piece_of, stretch, pieces, overlaps: 0 })
    }

    /// Gives every point a place of its own, for pictures that show values instead of a
    /// surface.
    pub fn by_vertex(mesh: &Mesh, place: impl Fn(u32) -> Vec2) -> Self {
        let corners: Vec<Vec2> = mesh.faces.iter().flat_map(|f| &f.verts).map(|&v| place(v)).collect();
        let mut starts = Vec::with_capacity(mesh.faces.len());
        let mut end = 0;
        for face in &mesh.faces {
            starts.push(end);
            end += face.verts.len();
        }
        Self { corners, starts, ..Self::default() }
    }

    /// Changes the places of some faces.
    pub fn place(&mut self, mesh: &Mesh, faces: &[u32], place: impl Fn(u32) -> Vec2) {
        for &face in faces {
            let start = self.starts[face as usize];
            for (i, &v) in mesh.faces[face as usize].verts.iter().enumerate() {
                self.corners[start + i] = place(v);
            }
        }
    }

    /// Places of all corners, one face after the other.
    pub fn corners(&self) -> &[Vec2] {
        &self.corners
    }

    /// Corners of a face in the order of its vertices.
    pub fn of(&self, face: usize) -> &[Vec2] {
        let end = self.starts.get(face + 1).copied().unwrap_or(self.corners.len());
        &self.corners[self.starts[face]..end]
    }

    /// Place of a vertex as seen from one of its faces.
    pub fn at(&self, mesh: &Mesh, face: usize, vertex: u32) -> Vec2 {
        self.corners[self.corner(mesh, face, vertex)]
    }

    /// Index of a vertex among the corners of all faces, as seen from one of its faces.
    pub(crate) fn corner(&self, mesh: &Mesh, face: usize, vertex: u32) -> usize {
        self.starts[face] + mesh.faces[face].verts.iter().position(|&v| v == vertex).unwrap_or(0)
    }

    /// Strongest distortion of any face.
    pub fn most_stretch(&self) -> f32 {
        self.stretch.iter().copied().fold(1.0, f32::max)
    }
}
