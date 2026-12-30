//! What is known about a mesh before it is cut.

use crate::mesh::Mesh;
use crate::triangulate::triangulate;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// An edge that exactly two faces share.
pub struct Link {
    pub face: usize,
    /// Corners where the edge begins, in this face and in the other one. The other face
    /// runs along it in the opposite direction.
    pub own: usize,
    pub other: usize,
    /// Cosine of the angle between both faces.
    pub bend: f32,
    pub length: f32,
}

pub struct Surface<'a> {
    pub mesh: &'a Mesh,
    /// First corner of each face.
    pub starts: Vec<usize>,
    pub normals: Vec<Vec3>,
    pub areas: Vec<f32>,
    pub links: Vec<Vec<Link>>,
    /// Triangles of each face as numbers of its corners.
    pub triangles: Vec<Vec<[usize; 3]>>,
}

impl<'a> Surface<'a> {
    pub fn new(mesh: &'a Mesh) -> Self {
        let mut count = 0;
        let mut starts = Vec::with_capacity(mesh.faces.len());
        let mut edges: HashMap<(u32, u32), Option<(usize, usize)>> = HashMap::with_capacity(mesh.faces.len() * 4);
        for (f, face) in mesh.faces.iter().enumerate() {
            starts.push(count);
            count += face.verts.len();
            for (i, edge) in face.edges().enumerate() {
                // An edge that is used twice in one direction belongs to nobody.
                edges.entry(edge).and_modify(|e| *e = None).or_insert(Some((f, i)));
            }
        }
        let vectors: Vec<Vec3> = mesh.faces.iter().map(|f| mesh.area_vector(&f.verts)).collect();
        let normals: Vec<Vec3> = vectors.iter().map(|v| v.normalize_or_zero()).collect();
        let link = |f: usize, i: usize, (a, b): (u32, u32)| {
            let (Some(Some(_)), Some(&Some((face, other)))) = (edges.get(&(a, b)), edges.get(&(b, a))) else {
                return None;
            };
            let length = mesh.positions[a as usize].distance(mesh.positions[b as usize]);
            (face != f).then(|| Link { face, own: i, other, bend: normals[f].dot(normals[face]), length })
        };
        let links = mesh.faces.iter().enumerate();
        let links = links.map(|(f, face)| face.edges().enumerate().filter_map(|(i, e)| link(f, i, e)).collect());
        let corners = |verts: &[u32]| -> Vec<[usize; 3]> {
            let corner = |v: u32| verts.iter().position(|&w| w == v).unwrap_or(0);
            triangulate(mesh, verts).into_iter().map(|t| t.map(corner)).collect()
        };
        Self {
            links: links.collect(),
            triangles: mesh.faces.iter().map(|f| corners(&f.verts)).collect(),
            areas: vectors.iter().map(|v| v.length()).collect(),
            normals,
            starts,
            mesh,
        }
    }

    pub fn corner_count(&self) -> usize {
        self.mesh.faces.iter().map(|f| f.verts.len()).sum()
    }

    pub fn point(&self, face: usize, corner: usize) -> Vec3 {
        self.mesh.positions[self.mesh.faces[face].verts[corner] as usize]
    }

    /// Corners of one face, seen from its front without distortion.
    pub fn flat(&self, face: usize) -> Vec<Vec2> {
        let axis = Axes::facing(self.normals[face]);
        let verts = &self.mesh.faces[face].verts;
        let origin = verts.first().map_or(Vec3::ZERO, |&v| self.mesh.positions[v as usize]);
        verts.iter().map(|&v| axis.project(self.mesh.positions[v as usize] - origin)).collect()
    }
}

/// Two directions that span a plane, seen from its front.
#[derive(Clone, Copy)]
pub struct Axes {
    right: Vec3,
    up: Vec3,
}

impl Axes {
    pub fn facing(normal: Vec3) -> Self {
        let normal = normal.try_normalize().unwrap_or(Vec3::Z);
        let hint = if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::NEG_Z };
        let right = hint.cross(normal).normalize();
        Self { right, up: normal.cross(right) }
    }

    pub fn project(&self, p: Vec3) -> Vec2 {
        Vec2::new(p.dot(self.right), p.dot(self.up))
    }
}
