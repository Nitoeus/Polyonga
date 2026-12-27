use crate::mesh::Mesh;
use crate::topology::EdgeMap;
use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// Edges that bend less than this many degrees are treated as flat and stay untouched.
const SHARP_ANGLE: f32 = 20.0;
/// Every round makes about four times as many faces, so big meshes get fewer rounds.
const MAX_FACES: usize = 250_000;

type CornerIndex = HashMap<(usize, u32), u32>;

/// Chamfers all sharp edges. Extra rounds chamfer the new edges again with a smaller
/// width, which approximates a rounded edge. The width is limited so faces never flip.
pub fn bevel(mesh: &Mesh, width: f32, rounds: u32) -> Mesh {
    let mut out = mesh.clone();
    let mut w = width;
    for _ in 0..rounds {
        if w <= 1e-5 || out.faces.len() > MAX_FACES {
            break;
        }
        out = chamfer(&out, w);
        w *= 0.3;
    }
    out
}

struct Corner {
    /// Movement of the corner per unit of bevel width.
    shift: Vec3,
    /// How far the corner slides along its outgoing and incoming edge.
    along_out: f32,
    along_in: f32,
}

fn chamfer(mesh: &Mesh, width: f32) -> Mesh {
    let edges = EdgeMap::new(mesh);
    let corners = corners(mesh, &edges);

    // Largest width that keeps every edge from shrinking to nothing.
    let mut w = width;
    for (face, face_corners) in mesh.faces.iter().zip(&corners) {
        for (i, (a, b)) in face.edges().enumerate() {
            let length = mesh.positions[a as usize].distance(mesh.positions[b as usize]);
            let shrink = face_corners[i].along_out + face_corners[(i + 1) % face_corners.len()].along_in;
            if shrink > 1e-6 {
                w = w.min(length * 0.95 / shrink);
            }
        }
    }

    let mut out = Mesh::default();
    let mut index = CornerIndex::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        let mut verts = Vec::with_capacity(face.verts.len());
        for (&v, corner) in face.verts.iter().zip(&corners[f]) {
            let new = out.push_vertex(mesh.positions[v as usize] + corner.shift * w);
            index.insert((f, v), new);
            verts.push(new);
        }
        out.push_face(verts, face.slot);
    }
    for (f, face) in mesh.faces.iter().enumerate() {
        for (a, b) in face.edges() {
            let Some(g) = edges.twin(a, b).filter(|&g| f < g) else { continue };
            out.push_face([index[&(f, b)], index[&(f, a)], index[&(g, a)], index[&(g, b)]], face.slot);
        }
    }
    cap_vertices(mesh, &edges, &index, &mut out);
    out.weld((w * 1e-2).clamp(1e-6, 1e-5));
    out
}

fn corners(mesh: &Mesh, edges: &EdgeMap) -> Vec<Vec<Corner>> {
    let normals: Vec<Vec3> = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
    let limit = SHARP_ANGLE.to_radians().cos();
    let sharp = |face: usize, a: u32, b: u32| {
        f32::from(edges.twin(a, b).is_some_and(|other| normals[face].dot(normals[other]) < limit))
    };
    let point = |v: u32| mesh.positions[v as usize];
    let face_corners = |(f, face): (usize, &crate::Face)| {
        let n = face.verts.len();
        (0..n)
            .map(|i| {
                let (prev, v, next) = (face.verts[(i + n - 1) % n], face.verts[i], face.verts[(i + 1) % n]);
                corner(point(prev), point(v), point(next), normals[f], sharp(f, prev, v), sharp(f, v, next))
            })
            .collect()
    };
    mesh.faces.iter().enumerate().map(face_corners).collect()
}

/// Position shift of a corner whose edges move inwards by `d_in` and `d_out`.
fn corner(prev: Vec3, p: Vec3, next: Vec3, normal: Vec3, d_in: f32, d_out: f32) -> Corner {
    let back = (prev - p).normalize_or_zero();
    let ahead = (next - p).normalize_or_zero();
    let cos = back.dot(ahead);
    let sin = ahead.cross(back).dot(normal);
    if sin.abs() < 1e-3 {
        let inwards = normal.cross(ahead).normalize_or_zero();
        return Corner { shift: inwards * d_in.max(d_out), along_out: 0.0, along_in: 0.0 };
    }
    Corner {
        shift: (ahead * d_in + back * d_out) / sin,
        along_out: (d_in + d_out * cos) / sin,
        along_in: (d_out + d_in * cos) / sin,
    }
}

/// Fills the hole left at each original vertex by walking the faces around it.
fn cap_vertices(mesh: &Mesh, edges: &EdgeMap, index: &CornerIndex, out: &mut Mesh) {
    let mut visited: HashSet<(usize, u32)> = HashSet::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        for &v in &face.verts {
            if visited.contains(&(f, v)) {
                continue;
            }
            let mut fan = Vec::new();
            let mut current = f;
            let closed = loop {
                if !visited.insert((current, v)) {
                    break current == f;
                }
                fan.push(index[&(current, v)]);
                let verts = &mesh.faces[current].verts;
                let i = verts.iter().position(|&x| x == v).unwrap_or(0);
                let prev = verts[(i + verts.len() - 1) % verts.len()];
                match edges.face(v, prev) {
                    Some(next) => current = next,
                    None => break false,
                }
            };
            if closed && fan.len() >= 3 {
                out.push_face(fan, face.slot);
            }
        }
    }
}
