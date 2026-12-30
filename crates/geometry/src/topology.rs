use crate::mesh::Mesh;
use std::collections::HashMap;

/// Maps each directed edge to the face that owns it.
pub struct EdgeMap(HashMap<(u32, u32), usize>);

impl EdgeMap {
    pub fn new(mesh: &Mesh) -> Self {
        let mut map = HashMap::with_capacity(mesh.faces.len() * 4);
        for (i, face) in mesh.faces.iter().enumerate() {
            for edge in face.edges() {
                map.entry(edge).or_insert(i);
            }
        }
        Self(map)
    }

    pub fn face(&self, a: u32, b: u32) -> Option<usize> {
        self.0.get(&(a, b)).copied()
    }

    /// Face on the other side of the directed edge `a -> b`.
    pub fn twin(&self, a: u32, b: u32) -> Option<usize> {
        self.face(b, a)
    }
}

/// Number of directed edges without exactly one opposite edge; zero for a watertight mesh.
pub fn open_edge_count(mesh: &Mesh) -> usize {
    let mut balance: HashMap<(u32, u32), (i32, i32)> = HashMap::new();
    for face in &mesh.faces {
        for (a, b) in face.edges() {
            let entry = balance.entry((a.min(b), a.max(b))).or_default();
            if a < b { entry.0 += 1 } else { entry.1 += 1 }
        }
    }
    balance.values().map(|(f, b)| (f - b).unsigned_abs() as usize).sum()
}

/// Every undirected edge once.
pub fn unique_edges(mesh: &Mesh) -> Vec<(u32, u32)> {
    let mut edges: Vec<_> =
        mesh.faces.iter().flat_map(|f| f.edges().map(|(a, b)| (a.min(b), a.max(b))).collect::<Vec<_>>()).collect();
    edges.sort_unstable();
    edges.dedup();
    edges
}

/// Edges worth drawing: open edges and edges where the surface bends more than `min_angle` radians.
pub fn feature_edges(mesh: &Mesh, min_angle: f32) -> Vec<(u32, u32)> {
    let normals: Vec<_> = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
    let limit = min_angle.cos();
    // Sorting brings both sides of an edge together, much faster than looking them up.
    let side = |(f, (a, b)): (usize, (u32, u32))| ((a.min(b), a.max(b)), a > b, f as u32);
    let faces = mesh.faces.iter().enumerate();
    let mut sides: Vec<_> = faces.flat_map(|(f, face)| face.edges().map(move |edge| side((f, edge)))).collect();
    sides.sort_unstable();
    let is_shown = |sides: &&[((u32, u32), bool, u32)]| {
        let edge = sides[0].0;
        // The first face counts where several have the same edge.
        let back = sides.iter().find(|(_, is_back, _)| *is_back || edge.0 == edge.1);
        match (sides[0].1, back) {
            (false, Some(back)) => {
                normals[sides[0].2 as usize].dot(normals[back.2 as usize]) < limit || mesh.sharp.contains(&edge)
            }
            _ => true,
        }
    };
    sides.chunk_by(|a, b| a.0 == b.0).filter(is_shown).map(|sides| sides[0].0).collect()
}
