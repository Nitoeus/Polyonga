use crate::mesh::Mesh;
use std::collections::HashMap;

struct Edge {
    /// Face that runs from the lower to the higher vertex, and the one that runs back.
    faces: [Option<usize>; 2],
    /// More than one face runs in the same direction.
    is_crowded: bool,
}

/// Numbered edges and the faces on both of their sides.
pub struct Links {
    ids: HashMap<(u32, u32), usize>,
    edges: Vec<Edge>,
}

impl Links {
    pub fn new(mesh: &Mesh) -> Self {
        let mut links = Self { ids: HashMap::with_capacity(mesh.faces.len() * 2), edges: Vec::new() };
        for (f, face) in mesh.faces.iter().enumerate() {
            for (a, b) in face.edges() {
                let id = *links.ids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    links.edges.push(Edge { faces: [None; 2], is_crowded: false });
                    links.edges.len() - 1
                });
                let edge = &mut links.edges[id];
                let side = &mut edge.faces[usize::from(a > b)];
                edge.is_crowded |= side.is_some();
                side.get_or_insert(f);
            }
        }
        links
    }

    pub fn len(&self) -> usize {
        self.edges.len()
    }

    /// Number of the edge between two neighboring vertices of a face.
    pub fn id(&self, a: u32, b: u32) -> usize {
        self.ids[&(a.min(b), a.max(b))]
    }

    /// Face on the other side of the directed edge `a -> b`.
    pub fn across(&self, a: u32, b: u32) -> Option<usize> {
        self.edges[self.id(a, b)].faces[usize::from(a < b)]
    }

    /// Edges that two faces share, with those faces.
    pub fn pairs(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        self.edges.iter().enumerate().filter(|(_, e)| !e.is_crowded).filter_map(|(id, e)| match e.faces {
            [Some(f), Some(g)] if f != g => Some((id, f, g)),
            _ => None,
        })
    }

    /// Vertices whose faces do not form simple rings; they are left alone.
    pub fn tangled(&self, mesh: &Mesh) -> Vec<bool> {
        let mut tangled = vec![false; mesh.positions.len()];
        for (&(a, b), &id) in &self.ids {
            if self.edges[id].is_crowded || a == b {
                tangled[a as usize] = true;
                tangled[b as usize] = true;
            }
        }
        let mut seen = vec![usize::MAX; mesh.positions.len()];
        for (f, face) in mesh.faces.iter().enumerate() {
            for &v in &face.verts {
                tangled[v as usize] |= seen[v as usize] == f;
                seen[v as usize] = f;
            }
        }
        tangled
    }
}
