//! New faces between open edges.

use super::region_border;
use crate::mesh::Mesh;
use crate::sharp::edge_key;
use crate::topology::EdgeMap;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet, HashSet};

type Edge = (u32, u32);

/// Vertices one after the other; a closed one leads back to its first vertex.
struct Chain {
    verts: Vec<u32>,
    is_closed: bool,
}

/// Puts directed edges into rows. `None` when a row branches.
fn chains(edges: &[Edge]) -> Option<Vec<Chain>> {
    let mut next: BTreeMap<u32, u32> = BTreeMap::new();
    let mut ends = BTreeSet::new();
    for &(a, b) in edges {
        if next.insert(a, b).is_some() || !ends.insert(b) {
            return None;
        }
    }
    let mut starts: Vec<u32> = next.keys().copied().filter(|v| !ends.contains(v)).collect();
    // What is left after the open rows are closed ones, which can start anywhere.
    starts.extend(next.keys().copied().filter(|v| ends.contains(v)));
    let mut out = Vec::new();
    for start in starts {
        let mut verts = vec![start];
        while let Some(v) = next.remove(&verts[verts.len() - 1]) {
            verts.push(v);
        }
        if verts.len() > 1 {
            let is_closed = verts[verts.len() - 1] == start;
            if is_closed {
                verts.pop();
            }
            out.push(Chain { verts, is_closed });
        }
    }
    Some(out)
}

/// Each edge as a new face beside it has to run, and the face that is already there.
fn open_edges(mesh: &Mesh, edges: &[Edge]) -> Result<Vec<(Edge, usize)>, String> {
    let map = EdgeMap::new(mesh);
    let unique: BTreeSet<Edge> = edges.iter().map(|&(a, b)| edge_key(a, b)).collect();
    unique
        .into_iter()
        .map(|(a, b)| match (map.face(a, b), map.face(b, a)) {
            (Some(f), None) => Ok(((b, a), f)),
            (None, Some(f)) => Ok(((a, b), f)),
            _ => Err("this only works at open edges; delete a face first".into()),
        })
        .collect()
}

pub(super) fn bridge_edges(mesh: &Mesh, edges: &[Edge]) -> Result<Mesh, String> {
    let open = open_edges(mesh, edges)?;
    let slot = open.first().map_or(0, |&(_, f)| mesh.faces[f].slot);
    let directed: Vec<Edge> = open.into_iter().map(|(e, _)| e).collect();
    let mut out = mesh.clone();
    connect(&mut out, &directed, slot)?;
    Ok(out)
}

pub(super) fn bridge_faces(mesh: &Mesh, faces: &[usize]) -> Result<Mesh, String> {
    let border = region_border(mesh, faces);
    let slot = faces.first().map_or(0, |&f| mesh.faces[f].slot);
    let gone: HashSet<usize> = faces.iter().copied().collect();
    let mut out = mesh.clone();
    let mut index = 0..;
    out.faces.retain(|_| index.next().is_some_and(|i: usize| !gone.contains(&i)));
    connect(&mut out, &border, slot)?;
    out.drop_unused();
    Ok(out)
}

fn connect(mesh: &mut Mesh, directed: &[Edge], slot: u16) -> Result<(), String> {
    let error = "select two separate rows of edges or two separate faces";
    let rows = chains(directed).ok_or(error)?;
    let [a, b] = &rows[..] else { return Err(error.into()) };
    if a.is_closed != b.is_closed || a.verts.iter().any(|v| b.verts.contains(v)) {
        return Err(error.into());
    }
    let mut one = a.verts.clone();
    // The two sides of a strip run in opposite directions.
    let mut two: Vec<u32> = b.verts.iter().rev().copied().collect();
    if a.is_closed {
        let turn = best_turn(mesh, &one, &two);
        two.rotate_left(turn);
        one.push(one[0]);
        two.push(two[0]);
    }
    let (n, m) = (one.len() - 1, two.len() - 1);
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        // Compares the progress on both sides without rounding.
        let (left, right) = ((i + 1) * m, (j + 1) * n);
        if i < n && j < m && left == right {
            mesh.push_face([one[i], one[i + 1], two[j + 1], two[j]], slot);
            (i, j) = (i + 1, j + 1);
        } else if j == m || (i < n && left < right) {
            mesh.push_face([one[i], one[i + 1], two[j]], slot);
            i += 1;
        } else {
            mesh.push_face([one[i], two[j + 1], two[j]], slot);
            j += 1;
        }
    }
    Ok(())
}

/// First vertex of the second loop that twists the strip the least.
fn best_turn(mesh: &Mesh, one: &[u32], two: &[u32]) -> usize {
    let at = |v: u32| mesh.positions[v as usize];
    let center = |list: &[u32]| list.iter().map(|&v| at(v)).sum::<Vec3>() / list.len() as f32;
    let (from, to) = (center(one), center(two));
    let twist = |turn: usize| -> f32 {
        let pair = |(i, &v): (usize, &u32)| {
            let other = two[(i * two.len() / one.len() + turn) % two.len()];
            (at(v) - from).distance_squared(at(other) - to)
        };
        one.iter().enumerate().map(pair).sum()
    };
    (0..two.len()).map(|t| (t, twist(t))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |b| b.0)
}

/// Direction in which a face continues beyond one of its edges.
pub fn outward(mesh: &Mesh, face: usize, (a, b): Edge) -> Vec3 {
    let along = mesh.positions[b as usize] - mesh.positions[a as usize];
    along.cross(mesh.face_normal(face)).normalize_or_zero()
}

/// Continues the surface beyond open edges and returns the moved edges.
pub(super) fn extrude_edges(mesh: &Mesh, edges: &[Edge], distance: f32) -> Result<(Mesh, Vec<Edge>), String> {
    let open = open_edges(mesh, edges)?;
    let mut directions: BTreeMap<u32, Vec<Vec3>> = BTreeMap::new();
    for &((b, a), face) in &open {
        let out = outward(mesh, face, (a, b));
        directions.entry(a).or_default().push(out);
        directions.entry(b).or_default().push(out);
    }
    let mut out = mesh.clone();
    let mut moved = BTreeMap::new();
    for (&v, list) in &directions {
        let mean = list.iter().sum::<Vec3>().try_normalize().unwrap_or(list[0]);
        let stretch = 1.0 / mean.dot(list[0]).max(0.3);
        moved.insert(v, out.push_vertex(mesh.positions[v as usize] + mean * distance * stretch));
    }
    let mut selected = Vec::new();
    for ((b, a), face) in open {
        out.push_face([b, a, moved[&a], moved[&b]], mesh.faces[face].slot);
        selected.push(edge_key(moved[&a], moved[&b]));
    }
    Ok((out, selected))
}
