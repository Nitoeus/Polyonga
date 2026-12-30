//! Catmull-Clark subdivision: rounds a mesh while it makes it finer.

use crate::mesh::{Face, Mesh};
use crate::sharp::edge_key;
use glam::Vec3;
use std::collections::{BTreeSet, HashMap};

struct Edge {
    middle: Vec3,
    /// Sum of the middles of its faces.
    faces: Vec3,
    count: u32,
    is_sharp: bool,
}

#[derive(Clone, Copy, Default)]
struct Around {
    faces: Vec3,
    face_count: f32,
    edges: Vec3,
    edge_count: f32,
    /// Far ends of the sharp edges.
    sharp: Vec3,
    sharp_count: u32,
}

/// Splits every face into quads and rounds the result. Marked edges, open edges and, unless
/// `crease` is zero, edges that bend by more than this many degrees stay sharp.
pub fn smooth_subdivide(mesh: &Mesh, levels: u32, crease: f32) -> Mesh {
    let mut creases = mesh.sharp.clone();
    if crease > 0.0 {
        creases.extend(crate::topology::feature_edges(mesh, crease.to_radians()));
    }
    let mut out = mesh.clone();
    for _ in 0..levels {
        (out, creases) = level(&out, &creases);
    }
    out
}

fn level(mesh: &Mesh, creases: &BTreeSet<(u32, u32)>) -> (Mesh, BTreeSet<(u32, u32)>) {
    let at = |v: u32| mesh.positions[v as usize];
    let centers: Vec<Vec3> = (0..mesh.faces.len()).map(|f| mesh.face_center(f)).collect();
    let mut numbers: HashMap<(u32, u32), u32> = HashMap::with_capacity(mesh.faces.len() * 2);
    let mut edges: Vec<((u32, u32), Edge)> = Vec::with_capacity(mesh.faces.len() * 2);
    let mut around = vec![Around::default(); mesh.positions.len()];
    for (face, &center) in mesh.faces.iter().zip(&centers) {
        for (a, b) in face.edges() {
            let key = edge_key(a, b);
            let number = *numbers.entry(key).or_insert_with(|| {
                let middle = (at(a) + at(b)) * 0.5;
                edges.push((key, Edge { middle, faces: Vec3::ZERO, count: 0, is_sharp: creases.contains(&key) }));
                edges.len() as u32 - 1
            });
            let edge = &mut edges[number as usize].1;
            edge.faces += center;
            edge.count += 1;
            around[a as usize].faces += center;
            around[a as usize].face_count += 1.0;
        }
    }
    for ((a, b), edge) in &mut edges {
        edge.is_sharp |= edge.count != 2;
        for (v, other) in [(*a, *b), (*b, *a)] {
            let vertex = &mut around[v as usize];
            vertex.edges += edge.middle;
            vertex.edge_count += 1.0;
            if edge.is_sharp {
                vertex.sharp += at(other);
                vertex.sharp_count += 1;
            }
        }
    }

    let (verts, edge_count) = (mesh.positions.len() as u32, edges.len() as u32);
    let mut out = Mesh::default();
    out.positions.extend(mesh.positions.iter().zip(&around).map(|(&p, around)| moved(p, around)));
    out.positions.extend(edges.iter().map(|(_, edge)| match edge.is_sharp {
        true => edge.middle,
        false => (edge.middle * 2.0 + edge.faces) * 0.25,
    }));
    out.positions.extend(&centers);
    for (f, face) in mesh.faces.iter().enumerate() {
        let n = face.verts.len();
        let middle = |i: usize| verts + numbers[&edge_key(face.verts[i % n], face.verts[(i + 1) % n])];
        for i in 0..n {
            let corners = [face.verts[i], middle(i), verts + edge_count + f as u32, middle(i + n - 1)];
            out.faces.push(Face::new(corners, face.slot));
        }
    }
    let halves = |marked: &BTreeSet<(u32, u32)>| {
        let known = marked.iter().filter_map(|key| Some((key, verts + numbers.get(key)?)));
        known.flat_map(|(&(a, b), middle)| [(a, middle), (b, middle)]).collect()
    };
    out.sharp = halves(&mesh.sharp);
    let creases = halves(creases);
    (out, creases)
}

fn moved(p: Vec3, around: &Around) -> Vec3 {
    let n = around.face_count;
    match around.sharp_count {
        _ if n == 0.0 => p,
        0 | 1 => (around.faces / n + around.edges / around.edge_count * 2.0 + p * (n - 3.0)) / n,
        2 => (p * 6.0 + around.sharp) * 0.125,
        _ => p,
    }
}
