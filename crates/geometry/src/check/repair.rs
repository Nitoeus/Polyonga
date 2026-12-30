use super::{Edge, check, is_degenerate};
use crate::mesh::{Face, Mesh};
use crate::sharp::edge_key;
use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// Vertices closer than this were meant to be one.
const SAME: f32 = 1e-5;
const PASSES: usize = 4;

/// Fixes what has one obvious solution: flat triangles, seams, holes and turned faces.
/// Edges with more than two faces need a person to decide.
pub fn repair(mesh: &Mesh) -> Mesh {
    let mut out = mesh.clone();
    out.drop_degenerate();
    for _ in 0..PASSES {
        let report = check(&out);
        if report.degenerate_faces.is_empty() && report.open_edges.is_empty() {
            break;
        }
        remove_flat(&mut out, &report.degenerate_faces);
        close_seams(&mut out);
    }
    turn_around(&mut out);
    fill_holes(&mut out, |_| true);
    turn_around(&mut out);
    out
}

fn turn_around(mesh: &mut Mesh) {
    for f in check(mesh).flipped_faces {
        mesh.faces[f].verts.reverse();
    }
}

/// Joins vertices, given as pairs to keep and to replace.
fn join(mesh: &mut Mesh, pairs: &[(u32, u32)]) {
    let mut target: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    for &(keep, drop) in pairs {
        let keep = target[keep as usize];
        let drop = target[drop as usize];
        target.iter_mut().filter(|t| **t == drop).for_each(|t| *t = keep);
    }
    mesh.remap(|v| target[v as usize]);
    mesh.drop_degenerate();
}

/// Removes faces without area. Neighbors take over the vertex in the middle of a long
/// side, so no gap appears.
fn remove_flat(mesh: &mut Mesh, faces: &[usize]) {
    let short: Vec<(u32, u32)> = faces
        .iter()
        .flat_map(|&f| mesh.faces[f].edges())
        .filter(|&(a, b)| mesh.positions[a as usize].distance(mesh.positions[b as usize]) < SAME)
        .collect();
    if !short.is_empty() {
        return join(mesh, &short);
    }
    let mut changed: HashSet<usize> = HashSet::new();
    for &f in faces {
        let [a, b, c] = mesh.faces[f].verts[..] else { continue };
        if !is_degenerate(mesh, f) {
            continue;
        }
        let length = |(a, b): Edge| mesh.positions[a as usize].distance(mesh.positions[b as usize]);
        let sides = [((a, b), c), ((b, c), a), ((c, a), b)];
        let Some(&((from, to), middle)) = sides.iter().max_by(|x, y| length(x.0).total_cmp(&length(y.0))) else {
            continue;
        };
        let neighbor = mesh.faces.iter().position(|n| n.edges().any(|e| e == (to, from)));
        let Some(neighbor) = neighbor.filter(|n| !changed.contains(n) && !mesh.faces[*n].verts.contains(&middle))
        else {
            continue;
        };
        let verts = &mut mesh.faces[neighbor].verts;
        if let Some(i) = verts.iter().position(|&v| v == to) {
            verts.insert(i + 1, middle);
        }
        mesh.faces[f].verts.clear();
        changed.extend([f, neighbor]);
    }
    mesh.drop_degenerate();
}

/// Joins vertices at open edges that lie at the same place.
fn close_seams(mesh: &mut Mesh) {
    let mut open: Vec<u32> = check(mesh).open_edges.into_iter().flat_map(|(a, b)| [a, b]).collect();
    open.sort_unstable();
    open.dedup();
    let cell = |p: Vec3| (p / (SAME * 2.0)).round().as_i64vec3();
    let mut places: HashMap<_, u32> = HashMap::new();
    let mut pairs = Vec::new();
    for v in open {
        match places.get(&cell(mesh.positions[v as usize])) {
            Some(&first) => pairs.push((first, v)),
            None => {
                places.insert(cell(mesh.positions[v as usize]), v);
            }
        }
    }
    if !pairs.is_empty() {
        join(mesh, &pairs);
    }
}

/// Closes every hole that has a wanted edge, given with the lower vertex first.
pub(crate) fn fill_holes(mesh: &mut Mesh, is_wanted: impl Fn(Edge) -> bool) {
    let mut owner: HashMap<Edge, u16> = HashMap::new();
    for face in &mesh.faces {
        owner.extend(face.edges().map(|e| (e, face.slot)));
    }
    // A cover runs opposite to the faces around the hole.
    let mut next: HashMap<u32, Vec<(u32, u16)>> = HashMap::new();
    for (&(a, b), &slot) in owner.iter().filter(|((a, b), _)| !owner.contains_key(&(*b, *a))) {
        next.entry(b).or_default().push((a, slot));
    }
    next.values_mut().for_each(|v| v.sort_unstable());
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        while let Some((mut current, slot)) = next.get_mut(&start).and_then(Vec::pop) {
            let mut verts = vec![start];
            while current != start && !verts.contains(&current) {
                verts.push(current);
                let Some((following, _)) = next.get_mut(&current).and_then(Vec::pop) else { break };
                current = following;
            }
            let mut border = (0..verts.len()).map(|i| edge_key(verts[i], verts[(i + 1) % verts.len()]));
            if current == start && verts.len() >= 3 && border.any(&is_wanted) {
                cover(mesh, verts, slot);
            }
        }
    }
}

/// One face over a flat hole, and a fan around the middle of a curved one.
fn cover(mesh: &mut Mesh, verts: Vec<u32>, slot: u16) {
    let points: Vec<Vec3> = verts.iter().map(|&v| mesh.positions[v as usize]).collect();
    let center = points.iter().sum::<Vec3>() / points.len() as f32;
    let normal = mesh.area_vector(&verts).normalize_or_zero();
    let size = points.iter().map(|p| p.distance(center)).fold(0.0, f32::max);
    if verts.len() == 3 || points.iter().all(|p| (*p - center).dot(normal).abs() < size * 0.01) {
        mesh.push_face(verts, slot);
        return;
    }
    let middle = mesh.push_vertex(center);
    for (i, &v) in verts.iter().enumerate() {
        mesh.faces.push(Face::new([v, verts[(i + 1) % verts.len()], middle], slot));
    }
}
