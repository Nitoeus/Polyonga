//! Finds the problems that make a model look wrong in a game engine or fail in a 3D print.

mod orient;
mod repair;

pub(crate) use repair::fill_holes;
pub use repair::repair;

use crate::mesh::Mesh;
use crate::triangulate::triangulate;
use std::collections::HashMap;

/// Triangles flatter than this, relative to their longest side, have no visible area.
const FLAT: f32 = 1e-5;

type Edge = (u32, u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub triangles: usize,
    /// Number of separate holes.
    pub holes: usize,
    /// Edges around the holes.
    pub open_edges: Vec<Edge>,
    /// Edges that more than two faces share.
    pub crowded_edges: Vec<Edge>,
    /// Faces that point inwards or against their neighbors.
    pub flipped_faces: Vec<usize>,
    /// Faces with triangles that have no area.
    pub degenerate_faces: Vec<usize>,
}

impl Report {
    /// Number of problems, counting each hole once.
    pub fn problems(&self) -> usize {
        self.holes + self.crowded_edges.len() + self.flipped_faces.len() + self.degenerate_faces.len()
    }

    pub fn is_clean(&self) -> bool {
        self.problems() == 0
    }
}

pub fn check(mesh: &Mesh) -> Report {
    let sides = sides(mesh);
    let edges = |wanted: fn(usize) -> bool| {
        let mut list: Vec<Edge> = sides.iter().filter(|(_, faces)| wanted(faces.len())).map(|(&e, _)| e).collect();
        list.sort_unstable();
        list
    };
    let open_edges = edges(|n| n == 1);
    Report {
        triangles: mesh.triangle_count(),
        holes: connected(&open_edges),
        crowded_edges: edges(|n| n > 2),
        open_edges,
        flipped_faces: orient::flipped(mesh, &sides),
        degenerate_faces: (0..mesh.faces.len()).filter(|&f| is_degenerate(mesh, f)).collect(),
    }
}

/// Faces at every edge, and whether they run from its lower to its higher vertex.
type Sides = HashMap<Edge, Vec<(usize, bool)>>;

fn sides(mesh: &Mesh) -> Sides {
    let mut sides = Sides::with_capacity(mesh.faces.len() * 2);
    for (f, face) in mesh.faces.iter().enumerate() {
        for (a, b) in face.edges() {
            sides.entry((a.min(b), a.max(b))).or_default().push((f, a < b));
        }
    }
    sides
}

fn is_degenerate(mesh: &Mesh, face: usize) -> bool {
    triangulate(mesh, &mesh.faces[face].verts).into_iter().any(|t| {
        let [a, b, c] = t.map(|v| mesh.positions[v as usize]);
        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
        (b - a).cross(c - a).length() <= longest * longest * FLAT
    })
}

/// Number of connected groups of edges.
fn connected(edges: &[Edge]) -> usize {
    let mut parent: HashMap<u32, u32> = edges.iter().flat_map(|&(a, b)| [(a, a), (b, b)]).collect();
    let mut groups = parent.len();
    let root = |parent: &mut HashMap<u32, u32>, mut v: u32| {
        while parent[&v] != v {
            let up = parent[&parent[&v]];
            parent.insert(v, up);
            v = up;
        }
        v
    };
    for &(a, b) in edges {
        let (a, b) = (root(&mut parent, a), root(&mut parent, b));
        if a != b {
            parent.insert(a, b);
            groups -= 1;
        }
    }
    groups
}
