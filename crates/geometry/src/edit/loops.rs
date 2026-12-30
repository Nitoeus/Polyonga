//! Rows of edges: finding them and cutting through them.

use crate::mesh::Mesh;
use crate::sharp::edge_key;
use crate::topology::EdgeMap;
use std::collections::{HashMap, HashSet};

/// The row of edges that continues an edge in both directions, including that edge.
pub fn edge_loop(mesh: &Mesh, edge: (u32, u32)) -> Vec<(u32, u32)> {
    let map = EdgeMap::new(mesh);
    let mut found = vec![edge_key(edge.0, edge.1)];
    let mut seen: HashSet<_> = found.iter().copied().collect();
    for (mut from, mut to) in [edge, (edge.1, edge.0)] {
        while let Some(next) = continuation(mesh, &map, from, to) {
            let key = edge_key(to, next);
            if !seen.insert(key) {
                break;
            }
            found.push(key);
            (from, to) = (to, next);
        }
    }
    found
}

/// Where the edge `from -> v` goes on: straight across a crossing of four edges, along an
/// open border, and around the end of a round shape.
fn continuation(mesh: &Mesh, map: &EdgeMap, from: u32, v: u32) -> Option<u32> {
    let (left, right) = (map.face(from, v), map.face(v, from));
    let neighbor = |f: usize, step: usize| {
        let verts = &mesh.faces[f].verts;
        verts.iter().position(|&x| x == v).map(|i| verts[(i + step) % verts.len()])
    };
    let mut spokes = Vec::new();
    if let Some(mut face) = left {
        loop {
            let next = neighbor(face, 1)?;
            if next == from || spokes.contains(&next) {
                break;
            }
            spokes.push(next);
            match map.face(next, v) {
                Some(f) => face = f,
                None if right.is_none() => return Some(next),
                None => return None,
            }
        }
    } else {
        let mut face = right?;
        loop {
            let before = neighbor(face, mesh.faces[face].verts.len() - 1)?;
            if spokes.contains(&before) {
                return None;
            }
            spokes.push(before);
            match map.face(v, before) {
                Some(f) => face = f,
                None => return Some(before),
            }
        }
    }
    match spokes[..] {
        [other] => Some(other),
        [first, last] => {
            let is_quad = |f: Option<usize>| f.is_some_and(|f| mesh.faces[f].verts.len() == 4);
            match (is_quad(left), is_quad(right)) {
                (false, true) => Some(first),
                (true, false) => Some(last),
                _ => None,
            }
        }
        [_, across, _] => Some(across),
        _ => None,
    }
}

/// Walks the strip of quads crossed by a cut through `edge`. Returns the cut edges,
/// all pointing the same way, and the quads in between.
fn quad_strip(mesh: &Mesh, map: &EdgeMap, edge: (u32, u32)) -> (Vec<(u32, u32)>, HashSet<usize>) {
    let mut cuts = vec![edge];
    let mut strip = HashSet::new();
    for forward in [true, false] {
        let (mut a, mut b) = edge;
        while let Some(f) = if forward { map.face(a, b) } else { map.face(b, a) } {
            let verts = &mesh.faces[f].verts;
            if verts.len() != 4 || !strip.insert(f) {
                break;
            }
            let first = if forward { a } else { b };
            let i = verts.iter().position(|&v| v == first).unwrap_or(0);
            let (near, far) = (verts[(i + 2) % 4], verts[(i + 3) % 4]);
            (a, b) = if forward { (far, near) } else { (near, far) };
            cuts.push((a, b));
        }
    }
    (cuts, strip)
}

pub(super) fn loop_cut(mesh: &Mesh, edge: (u32, u32), position: f32) -> Result<Mesh, String> {
    let map = EdgeMap::new(mesh);
    if map.face(edge.0, edge.1).is_none() && map.face(edge.1, edge.0).is_none() {
        return Err("the edge does not exist".into());
    }
    let (cuts, strip) = quad_strip(mesh, &map, edge);
    let mut out = mesh.without_faces();
    let mut points: HashMap<(u32, u32), u32> = HashMap::new();
    for (a, b) in cuts {
        points
            .entry((a.min(b), a.max(b)))
            .or_insert_with(|| out.push_vertex(mesh.positions[a as usize].lerp(mesh.positions[b as usize], position)));
    }
    points.iter().for_each(|(&(a, b), &p)| out.split_sharp(a, b, p));
    for (f, face) in mesh.faces.iter().enumerate() {
        let mut verts = Vec::with_capacity(face.verts.len() + 2);
        let mut cut_at = Vec::new();
        for (a, b) in face.edges() {
            verts.push(a);
            if let Some(&p) = points.get(&(a.min(b), a.max(b))) {
                cut_at.push(verts.len());
                verts.push(p);
            }
        }
        match cut_at[..] {
            [i, j] if strip.contains(&f) => {
                let rest: Vec<u32> = verts[j..].iter().chain(&verts[..=i]).copied().collect();
                out.push_face(verts[i..=j].to_vec(), face.slot);
                out.push_face(rest, face.slot);
            }
            _ => out.push_face(verts, face.slot),
        }
    }
    Ok(out)
}
