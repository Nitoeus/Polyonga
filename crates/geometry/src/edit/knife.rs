//! Splitting faces along lines.

use crate::mesh::{Face, Mesh};
use crate::sharp::edge_key;
use crate::triangulate::{project, signed_area};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// Closer to the end of an edge than this, a cut runs through the vertex.
const END: f32 = 1e-3;

/// Place where a cut begins, bends, crosses an edge or ends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum CutPoint {
    Vert {
        vert: u32,
    },
    /// `at` is 0..1 from the first to the second vertex.
    Edge {
        edge: (u32, u32),
        at: f32,
    },
    Face {
        face: usize,
        position: Vec3,
    },
}

impl CutPoint {
    pub(super) fn check(&self, mesh: &Mesh) -> Result<(), String> {
        let is_known = match *self {
            Self::Vert { vert } => (vert as usize) < mesh.positions.len(),
            Self::Edge { edge: (a, b), at } => {
                let joins = |f: &Face| f.edges().any(|e| e == (a, b) || e == (b, a));
                at.is_finite() && mesh.faces.iter().any(joins)
            }
            Self::Face { face, position } => face < mesh.faces.len() && position.is_finite(),
        };
        if is_known { Ok(()) } else { Err("a point of the cut does not exist".into()) }
    }

    pub fn position(&self, mesh: &Mesh) -> Vec3 {
        let at = |v: u32| mesh.positions[v as usize];
        match *self {
            Self::Vert { vert } => at(vert),
            Self::Edge { edge: (a, b), at: t } => at(a).lerp(at(b), t),
            Self::Face { position, .. } => position,
        }
    }
}

/// Cuts along a path and returns the new edges. Ends inside of a face are left out, because
/// a face can only be split from border to border.
pub(super) fn cut(mesh: &mut Mesh, points: &[CutPoint]) -> Result<Vec<(u32, u32)>, String> {
    let mut on_edges: HashMap<(u32, u32), Vec<(f32, u32)>> = HashMap::new();
    let mut stops: Vec<(u32, bool)> = Vec::new();
    for point in points {
        let stop = match *point {
            CutPoint::Vert { vert } => (vert, true),
            CutPoint::Edge { edge: (a, b), at } => {
                let t = if a < b { at } else { 1.0 - at };
                let key = edge_key(a, b);
                let list = on_edges.entry(key).or_default();
                if t < END {
                    (key.0, true)
                } else if t > 1.0 - END {
                    (key.1, true)
                } else if let Some(&(_, v)) = list.iter().find(|(known, _)| (known - t).abs() < END) {
                    (v, true)
                } else {
                    let (from, to) = (mesh.positions[key.0 as usize], mesh.positions[key.1 as usize]);
                    let v = mesh.push_vertex(from.lerp(to, t));
                    list.push((t, v));
                    (v, true)
                }
            }
            CutPoint::Face { face, position } => {
                let normal = mesh.face_normal(face);
                let height = (position - mesh.face_center(face)).dot(normal);
                (mesh.push_vertex(position - normal * height), false)
            }
        };
        if stops.last().is_none_or(|last| last.0 != stop.0) {
            stops.push(stop);
        }
    }
    insert_points(mesh, on_edges);

    let mut new = Vec::new();
    let mut path: Vec<u32> = Vec::new();
    for (v, is_border) in stops {
        if !is_border {
            if !path.is_empty() {
                path.push(v);
            }
            continue;
        }
        if !path.is_empty() {
            path.push(v);
            let around: Vec<usize> = (0..mesh.faces.len()).filter(|&f| mesh.faces[f].verts.contains(&v)).collect();
            if split(mesh, &path, &around) {
                new.extend(path.windows(2).map(|w| edge_key(w[0], w[1])));
            }
        }
        path = vec![v];
    }
    if new.is_empty() {
        return Err("the cut has to cross a face from one side to another".into());
    }
    Ok(new)
}

fn insert_points(mesh: &mut Mesh, mut on_edges: HashMap<(u32, u32), Vec<(f32, u32)>>) {
    on_edges.retain(|_, list| !list.is_empty());
    on_edges.values_mut().for_each(|list| list.sort_by(|a, b| a.0.total_cmp(&b.0)));
    for face in &mut mesh.faces {
        if !face.edges().any(|(a, b)| on_edges.contains_key(&edge_key(a, b))) {
            continue;
        }
        let mut verts = Vec::with_capacity(face.verts.len() + 2);
        for (a, b) in face.edges() {
            verts.push(a);
            let points = on_edges.get(&edge_key(a, b)).into_iter().flatten().map(|p| p.1);
            if a < b { verts.extend(points) } else { verts.extend(points.rev()) }
        }
        face.verts = verts;
    }
    for ((mut a, b), list) in on_edges {
        for (_, v) in list {
            mesh.split_sharp(a, b, v);
            a = v;
        }
    }
}

/// Splits one of the faces along a path from one of its corners to another one.
fn split(mesh: &mut Mesh, path: &[u32], among: &[usize]) -> bool {
    let (Some(&p), Some(&q)) = (path.first(), path.last()) else { return false };
    let inner = &path[1..path.len() - 1];
    if p == q {
        return false;
    }
    let mut best: Option<(f32, usize, [Vec<u32>; 2])> = None;
    for &f in among {
        let verts = &mesh.faces[f].verts;
        let at = |v: u32| verts.iter().position(|&x| x == v);
        let (Some(i), Some(j)) = (at(p), at(q)) else { continue };
        let n = verts.len();
        if inner.is_empty() && (i.abs_diff(j) == 1 || i.abs_diff(j) == n - 1) {
            continue;
        }
        let around = |from: usize, to: usize| (0..=(to + n - from) % n).map(move |k| verts[(from + k) % n]);
        let one: Vec<u32> = around(i, j).chain(inner.iter().rev().copied()).collect();
        let two: Vec<u32> = around(j, i).chain(inner.iter().copied()).collect();
        let area = mesh.area_vector(verts);
        let (normal, center) = (area.normalize_or_zero(), mesh.face_center(f));
        let flat = |v: u32| project(mesh.positions[v as usize], area);
        let outline: Vec<Vec2> = verts.iter().map(|&v| flat(v)).collect();
        let is_inside = path.windows(2).all(|w| contains(&outline, (flat(w[0]) + flat(w[1])) * 0.5));
        let least = signed_area(&outline) * 1e-6;
        let is_real = |part: &[u32]| signed_area(&part.iter().map(|&v| flat(v)).collect::<Vec<_>>()) > least;
        if !is_inside || !is_real(&one) || !is_real(&two) {
            continue;
        }
        let off = path.iter().map(|&v| (mesh.positions[v as usize] - center).dot(normal).abs()).fold(0.0, f32::max);
        // A bent face is never exactly flat, but another face at the same corners is far away.
        if off < area.length().sqrt() * 0.5 && best.as_ref().is_none_or(|b| off < b.0) {
            best = Some((off, f, [one, two]));
        }
    }
    let Some((_, f, [one, two])) = best else { return false };
    let slot = mesh.faces[f].slot;
    mesh.faces[f].verts = one;
    mesh.push_face(two, slot);
    true
}

fn contains(outline: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// Joins vertices that share a face by new edges across it.
pub(super) fn connect(mesh: &mut Mesh, verts: &[u32]) -> Result<Vec<(u32, u32)>, String> {
    let selected: BTreeSet<u32> = verts.iter().copied().collect();
    let mut new = Vec::new();
    for f in 0..mesh.faces.len() {
        let corners: Vec<u32> = mesh.faces[f].verts.iter().copied().filter(|v| selected.contains(v)).collect();
        let pairs = match corners.len() {
            0 | 1 => 0,
            2 => 1,
            n => n,
        };
        let mut among = vec![f];
        for i in 0..pairs {
            let pair = [corners[i], corners[(i + 1) % corners.len()]];
            if split(mesh, &pair, &among) {
                among.push(mesh.faces.len() - 1);
                new.push(edge_key(pair[0], pair[1]));
            }
        }
    }
    if new.is_empty() {
        return Err("select two points on opposite sides of a face".into());
    }
    Ok(new)
}
