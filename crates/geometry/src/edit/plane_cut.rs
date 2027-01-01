//! Straight cuts through a mesh at measured places along an axis.

use crate::mesh::{Face, Mesh};
use crate::modifiers::Axis;
use crate::sharp::edge_key;
use crate::symmetry::Plane;
use crate::triangulate::triangulate;
use std::collections::{BTreeSet, HashMap};

type Edge = (u32, u32);

/// Splits the given faces, or all of them, where they cross the planes. The shape stays the
/// same. Returns the new edges as well.
pub(super) fn plane_cut(mesh: &Mesh, axis: Axis, at: &[f32], faces: &[usize]) -> Result<(Mesh, Vec<Edge>), String> {
    let mut out = mesh.clone();
    let mut wanted = vec![faces.is_empty(); mesh.faces.len()];
    faces.iter().for_each(|&f| wanted[f] = true);
    let mut ends = BTreeSet::new();
    for &at in at {
        // The planes are parallel, so a later cut never divides the edges of an earlier one.
        ends.extend(cut_once(&mut out, Plane { axis, at }, &mut wanted));
    }
    if ends.is_empty() {
        return Err("the cut does not touch the model".into());
    }
    Ok((out, ends.into_iter().collect()))
}

fn cut_once(mesh: &mut Mesh, plane: Plane, wanted: &mut Vec<bool>) -> Vec<Edge> {
    let near = mesh.bounds().size().max_element() * 1e-5;
    let depth: Vec<f32> = mesh.positions.iter().map(|&p| plane.side(p)).collect();
    // -1, 0 or 1: below the plane, on it or above it.
    let mut side: Vec<i8> = depth.iter().map(|d| if d.abs() <= near { 0 } else { d.signum() as i8 }).collect();
    let mut points: HashMap<Edge, u32> = HashMap::new();
    let mut new_edges = Vec::new();
    let old = std::mem::take(&mut mesh.faces);
    let old_wanted = std::mem::take(wanted);
    let mut whole = Vec::new();
    for (face, is_wanted) in old.into_iter().zip(old_wanted) {
        let has = |sign: i8| face.verts.iter().any(|&v| side[v as usize] == sign);
        if !is_wanted || !has(1) || !has(-1) {
            whole.push(mesh.faces.len());
            mesh.faces.push(face);
            wanted.push(is_wanted);
            continue;
        }
        let parts = if is_simple(&face.verts, &side) {
            vec![face.verts.clone()]
        } else {
            triangulate(mesh, &face.verts).into_iter().map(Vec::from).collect()
        };
        for part in parts {
            let (mut above, mut below, mut middle) = (Vec::new(), Vec::new(), Vec::new());
            let part = Face::new(part, face.slot);
            for (a, b) in part.edges() {
                let (from, to) = (side[a as usize], side[b as usize]);
                if from >= 0 {
                    above.push(a);
                }
                if from <= 0 {
                    below.push(a);
                }
                if from == 0 {
                    middle.push(a);
                }
                if from * to < 0 {
                    let key = edge_key(a, b);
                    let point = *points.entry(key).or_insert_with(|| {
                        let (from, to) = (depth[key.0 as usize], depth[key.1 as usize]);
                        let [a, b] = [key.0, key.1].map(|v| mesh.positions[v as usize]);
                        let mut p = a.lerp(b, from / (from - to));
                        p[plane.axis as usize] = plane.at;
                        side.push(0);
                        mesh.push_vertex(p)
                    });
                    [&mut above, &mut below, &mut middle].into_iter().for_each(|list| list.push(point));
                }
            }
            let is_cut = [&above, &below].iter().all(|half| half.iter().any(|&v| side[v as usize] != 0));
            if !is_cut {
                mesh.faces.push(part);
                wanted.push(true);
                continue;
            }
            for half in [above, below] {
                mesh.push_face(half, face.slot);
                wanted.push(true);
            }
            if let [a, b] = middle[..] {
                new_edges.push(edge_key(a, b));
            }
        }
    }
    // Faces that stay whole get the new corners of their neighbors, or there would be gaps.
    for f in whole {
        let face = &mesh.faces[f];
        if face.edges().any(|(a, b)| points.contains_key(&edge_key(a, b))) {
            let corners = face.edges().flat_map(|(a, b)| [Some(a), points.get(&edge_key(a, b)).copied()]);
            mesh.faces[f].verts = corners.flatten().collect();
        }
    }
    points.iter().for_each(|(&(a, b), &p)| mesh.split_sharp(a, b, p));
    new_edges
}

/// True when the plane crosses the outline exactly twice and only touches it there, so that
/// one straight line divides the face.
fn is_simple(verts: &[u32], side: &[i8]) -> bool {
    let n = verts.len();
    let at = |i: usize| side[verts[i % n] as usize];
    let is_passed = |i: usize| at(i) != 0 || at(i + n - 1) * at(i + 1) < 0;
    let signs: Vec<i8> = (0..n).map(at).filter(|s| *s != 0).collect();
    let changes = (0..signs.len()).filter(|&i| signs[i] != signs[(i + 1) % signs.len()]).count();
    changes == 2 && (0..n).all(is_passed)
}
