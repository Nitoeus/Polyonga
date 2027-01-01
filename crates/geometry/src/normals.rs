//! Normals for smooth shading. Edges that bend more than a limit stay sharp.

use crate::mesh::Mesh;
use crate::sculpt::Surroundings;
use crate::sharp::edge_key;
use glam::Vec3;
use std::collections::HashMap;

/// Keeps the corners of a box sharp and makes an 8-sided cylinder round.
pub const DEFAULT_SMOOTH: f32 = 50.0;

/// Edges right at the limit count as smooth, whatever rounding does to their angle.
pub(crate) const TOLERANCE: f32 = 0.1;

/// One normal for every corner of every face.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Normals {
    normals: Vec<Vec3>,
    /// Index of the first corner of each face.
    starts: Vec<usize>,
    angle: f32,
}

/// Which corners share a normal. Stays the same while a surface changes its form, so that no
/// edge becomes sharp or smooth on the way.
#[derive(Debug)]
pub struct Shading {
    /// The first corner with the same normal, for every corner.
    first: Vec<usize>,
    starts: Vec<usize>,
    angle: f32,
}

impl Shading {
    /// `angle` in degrees: faces that meet at a larger one are not blended.
    pub fn new(mesh: &Mesh, angle: f32) -> Self {
        let mut starts = Vec::with_capacity(mesh.faces.len());
        let mut count = 0;
        for face in &mesh.faces {
            starts.push(count);
            count += face.verts.len();
        }
        let areas: Vec<Vec3> = mesh.faces.iter().map(|f| mesh.area_vector(&f.verts)).collect();
        let mut groups = Groups((0..count).collect());
        join_smooth_corners(mesh, &starts, &areas, angle, &mut groups);
        Self { first: (0..count).map(|i| groups.find(i)).collect(), starts, angle }
    }

    /// Normals of a mesh with the same faces.
    pub fn normals(&self, mesh: &Mesh) -> Normals {
        let Self { first, starts, angle } = self;
        let areas: Vec<Vec3> = mesh.faces.iter().map(|f| mesh.area_vector(&f.verts)).collect();
        let mut sums = vec![Vec3::ZERO; first.len()];
        for (f, face) in mesh.faces.iter().enumerate() {
            for i in 0..face.verts.len() {
                // Large faces count more, so that flat sides next to a rounded edge stay flat.
                sums[first[starts[f] + i]] += areas[f] * corner_angle(mesh, &face.verts, i);
            }
        }
        let mut normals = Vec::with_capacity(first.len());
        for (f, face) in mesh.faces.iter().enumerate() {
            let own = areas[f].try_normalize().unwrap_or(Vec3::Y);
            for i in 0..face.verts.len() {
                normals.push(sums[first[starts[f] + i]].try_normalize().unwrap_or(own));
            }
        }
        Normals { normals, starts: starts.clone(), angle: *angle }
    }
}

impl Normals {
    /// `angle` in degrees: faces that meet at a larger one are not blended.
    pub fn smooth(mesh: &Mesh, angle: f32) -> Self {
        Shading::new(mesh, angle).normals(mesh)
    }

    /// Computes the normals at some vertices again after the mesh moved there.
    pub fn update(&mut self, mesh: &Mesh, around: &Surroundings, verts: &[u32]) {
        let limit = (self.angle + TOLERANCE).min(180.0).to_radians().cos();
        for &v in verts {
            // Corner, neighbors after and before it, area and share of the normal.
            let corners: Vec<(usize, u32, u32, Vec3, Vec3)> = around
                .of(v)
                .iter()
                .filter_map(|&f| {
                    let face = &mesh.faces[f as usize].verts;
                    let (n, i) = (face.len(), face.iter().position(|&w| w == v)?);
                    let area = mesh.area_vector(face);
                    let share = area * corner_angle(mesh, face, i);
                    Some((self.starts[f as usize] + i, face[(i + 1) % n], face[(i + n - 1) % n], area, share))
                })
                .collect();
            let mut groups = Groups((0..corners.len()).collect());
            for (i, one) in corners.iter().enumerate() {
                let mut others = corners.iter().enumerate().filter(|(_, other)| other.2 == one.1);
                let (Some((j, other)), None) = (others.next(), others.next()) else { continue };
                let is_single = corners.iter().filter(|c| c.1 == one.1).count() == 1;
                let is_smooth = one.3.normalize_or_zero().dot(other.3.normalize_or_zero()) >= limit;
                if is_single && is_smooth && !mesh.sharp.contains(&edge_key(v, one.1)) {
                    groups.join(i, j);
                }
            }
            let mut sums = vec![Vec3::ZERO; corners.len()];
            for (i, corner) in corners.iter().enumerate() {
                sums[groups.find(i)] += corner.4;
            }
            for (i, corner) in corners.iter().enumerate() {
                let own = corner.3.try_normalize().unwrap_or(Vec3::Y);
                self.normals[corner.0] = sums[groups.find(i)].try_normalize().unwrap_or(own);
            }
        }
    }

    /// Takes the normals of the same mesh at rest after something changed each of them.
    pub(crate) fn follow(&mut self, rest: &Self, mesh: &Mesh, change: impl Fn(u32, Vec3) -> Vec3) {
        let verts = mesh.faces.iter().flat_map(|f| &f.verts);
        for ((to, &from), &v) in self.normals.iter_mut().zip(&rest.normals).zip(verts) {
            *to = change(v, from);
        }
    }

    /// The normals of all corners, one face after the other.
    pub fn corners(&self) -> &[Vec3] {
        &self.normals
    }

    /// Place of a vertex of a face in [`Self::corners`].
    pub fn corner(&self, mesh: &Mesh, face: usize, vertex: u32) -> usize {
        self.starts[face] + mesh.faces[face].verts.iter().position(|&v| v == vertex).unwrap_or(0)
    }

    /// Largest angle in degrees that was blended.
    pub fn angle(&self) -> f32 {
        (self.angle + TOLERANCE).min(180.0)
    }

    /// Normal of a vertex as seen from one of its faces.
    pub fn at(&self, mesh: &Mesh, face: usize, vertex: u32) -> Vec3 {
        self.normals[self.corner(mesh, face, vertex)]
    }
}

/// A face with its corners at the start and at the end of an edge.
type Side = (usize, usize, usize);

/// Corners of two faces belong together at both ends of a smooth edge.
fn join_smooth_corners(mesh: &Mesh, starts: &[usize], areas: &[Vec3], angle: f32, groups: &mut Groups) {
    let limit = (angle + TOLERANCE).min(180.0).to_radians().cos();
    let mut edges: HashMap<(u32, u32), Vec<Side>> = HashMap::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        let n = face.verts.len();
        for i in 0..n {
            let j = (i + 1) % n;
            edges.entry((face.verts[i], face.verts[j])).or_default().push((f, starts[f] + i, starts[f] + j));
        }
    }
    for (&(a, b), sides) in edges.iter().filter(|((a, b), _)| a < b) {
        if mesh.sharp.contains(&(a, b)) {
            continue;
        }
        // Where more than two faces meet, it is unclear which of them belong together.
        let (&[one], Some(&[other])) = (&sides[..], edges.get(&(b, a)).map(|s| &s[..])) else { continue };
        let (n, m) = (areas[one.0].normalize_or_zero(), areas[other.0].normalize_or_zero());
        if n.dot(m) >= limit {
            groups.join(one.1, other.2);
            groups.join(one.2, other.1);
        }
    }
}

fn corner_angle(mesh: &Mesh, verts: &[u32], i: usize) -> f32 {
    let at = |i: usize| mesh.positions[verts[i % verts.len()] as usize];
    let (before, after) = (at(i + verts.len() - 1) - at(i), at(i + 1) - at(i));
    before.normalize_or_zero().dot(after.normalize_or_zero()).clamp(-1.0, 1.0).acos()
}

/// Sets of corners that share a normal. Every entry leads to the first one of its set.
struct Groups(Vec<usize>);

impl Groups {
    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}
