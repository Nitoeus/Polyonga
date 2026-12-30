//! The surface of all parts of a model in one piece, to find what a brush reaches.

use super::Segment;
use crate::Mesh;
use crate::bvh::Bvh;
use glam::Vec3;
use std::collections::HashMap;
use std::ops::Range;

/// A place on the surface at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightSpot {
    pub place: Vec3,
    pub(super) face: usize,
}

pub(super) struct Part {
    pub points: Range<usize>,
    pub faces: Range<usize>,
}

pub(super) struct Skin {
    pub mesh: Mesh,
    pub parts: Vec<Part>,
    /// First of the points in the same place of a part. Only this one has weights and links.
    pub first: Vec<u32>,
    /// Neighbors of every point, and where its list begins.
    links: Vec<u32>,
    starts: Vec<usize>,
    tree: Bvh,
    /// Points that were seen in the search with this number.
    seen: Vec<u32>,
    search: u32,
}

impl Skin {
    pub fn new(meshes: impl IntoIterator<Item = Mesh>) -> Self {
        let mut mesh = Mesh::default();
        let (mut parts, mut first) = (Vec::new(), Vec::new());
        for part in meshes {
            let (points, faces) = (mesh.positions.len(), mesh.faces.len());
            let mut places: HashMap<[u32; 3], u32> = HashMap::with_capacity(part.positions.len());
            first.extend(part.positions.iter().enumerate().map(|(v, p)| {
                let place = (*p + Vec3::ZERO).to_array().map(f32::to_bits);
                *places.entry(place).or_insert((points + v) as u32)
            }));
            mesh.append(&part);
            parts.push(Part { points: points..mesh.positions.len(), faces: faces..mesh.faces.len() });
        }
        let edges = mesh.faces.iter().flat_map(|f| f.edges());
        let edges = edges.map(|(a, b)| (first[a as usize], first[b as usize])).filter(|(a, b)| a != b);
        let mut pairs: Vec<(u32, u32)> = edges.flat_map(|(a, b)| [(a, b), (b, a)]).collect();
        pairs.sort_unstable();
        pairs.dedup();
        let count = mesh.positions.len();
        Self {
            starts: (0..=count).map(|v| pairs.partition_point(|p| (p.0 as usize) < v)).collect(),
            links: pairs.into_iter().map(|p| p.1).collect(),
            tree: Bvh::new(&mesh),
            seen: vec![0; count],
            search: 0,
            mesh,
            parts,
            first,
        }
    }

    pub fn around(&self, point: usize) -> &[u32] {
        &self.links[self.starts[point]..self.starts[point + 1]]
    }

    pub fn spot(&self, part: usize, face: usize, corners: [(u32, f32); 3]) -> WeightSpot {
        let Part { points, faces } = &self.parts[part];
        let place = corners.iter().map(|&(v, share)| self.mesh.positions[points.start + v as usize] * share).sum();
        WeightSpot { place, face: faces.start + face }
    }

    pub fn closest(&self, point: Vec3) -> Option<WeightSpot> {
        let near = self.tree.nearest(point, None, |_| 0.0)?;
        Some(WeightSpot { place: near.point, face: near.face })
    }

    /// Points that a brush reaches over the surface between two places, with their distance.
    /// At least one, so that models with large faces can be painted anywhere.
    pub fn near(&mut self, from: &WeightSpot, to: &WeightSpot, radius: f32) -> Vec<(u32, f32)> {
        self.search += 1;
        let line = Segment { head: from.place, tail: to.place };
        let mut open: Vec<u32> = Vec::new();
        for &v in [from.face, to.face].into_iter().flat_map(|f| &self.mesh.faces[f].verts) {
            visit(&mut self.seen, self.search, &mut open, self.first[v as usize]);
        }
        let mut out = Vec::new();
        while let Some(v) = open.pop() {
            let distance = line.distance(self.mesh.positions[v as usize]);
            if distance >= radius {
                continue;
            }
            out.push((v, distance));
            for &next in &self.links[self.starts[v as usize]..self.starts[v as usize + 1]] {
                visit(&mut self.seen, self.search, &mut open, next);
            }
        }
        if out.is_empty() {
            let distance = |v: &&u32| self.mesh.positions[**v as usize].distance(to.place);
            let verts = self.mesh.faces[to.face].verts.iter();
            let closest = verts.min_by(|a, b| distance(a).total_cmp(&distance(b)));
            out.extend(closest.map(|&v| (self.first[v as usize], 0.0)));
        }
        out
    }
}

/// Adds a point to the search once.
fn visit(seen: &mut [u32], search: u32, open: &mut Vec<u32>, point: u32) {
    if seen[point as usize] != search {
        seen[point as usize] = search;
        open.push(point);
    }
}
