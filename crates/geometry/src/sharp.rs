//! Edges that stay sharp on smooth objects.

use crate::mesh::Mesh;
use crate::normals::TOLERANCE;
use crate::topology::unique_edges;
use std::collections::HashMap;

/// An edge is stored with its lower vertex first.
pub fn edge_key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

impl Mesh {
    /// Same vertices and marks, for operations that build the faces anew.
    pub(crate) fn without_faces(&self) -> Self {
        Self { positions: self.positions.clone(), faces: Vec::new(), sharp: self.sharp.clone() }
    }

    /// Replaces vertices by others.
    pub(crate) fn remap(&mut self, target: impl Fn(u32) -> u32) {
        self.faces.iter_mut().flat_map(|f| &mut f.verts).for_each(|v| *v = target(*v));
        let edges = std::mem::take(&mut self.sharp);
        self.sharp = edges.iter().map(|&(a, b)| edge_key(target(a), target(b))).filter(|(a, b)| a != b).collect();
    }

    /// Hands the mark of an edge to its two halves.
    pub(crate) fn split_sharp(&mut self, a: u32, b: u32, middle: u32) {
        if self.sharp.remove(&edge_key(a, b)) {
            self.sharp.extend([edge_key(a, middle), edge_key(middle, b)]);
        }
    }

    /// Marks every edge that smooth shading with this angle in degrees leaves sharp, so that
    /// the mesh looks the same with any larger one.
    pub fn mark_sharp(&mut self, angle: f32) {
        let normals: Vec<_> = (0..self.faces.len()).map(|f| self.face_normal(f)).collect();
        let limit = if angle > 0.0 { (angle + TOLERANCE).min(180.0).to_radians().cos() } else { f32::INFINITY };
        let mut sides: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for (f, face) in self.faces.iter().enumerate() {
            face.edges().for_each(|(a, b)| sides.entry(edge_key(a, b)).or_default().push(f));
        }
        let bends = |faces: &Vec<usize>| matches!(faces[..], [a, b] if normals[a].dot(normals[b]) < limit);
        self.sharp.extend(sides.iter().filter(|(_, faces)| bends(faces)).map(|(&edge, _)| edge));
    }

    /// Forgets marks of edges that are gone.
    pub(crate) fn prune_sharp(&mut self) {
        if !self.sharp.is_empty() {
            let known = unique_edges(self);
            self.sharp.retain(|e| known.binary_search(e).is_ok());
        }
    }
}
