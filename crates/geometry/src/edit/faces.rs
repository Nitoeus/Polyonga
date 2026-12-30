//! Operations on faces.

use crate::mesh::{Face, Mesh};
use crate::sharp::edge_key;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Corner of a face.
type Corner = (usize, u32);

/// One corner that stands for all corners of a region that meet along edges. Faces that only
/// touch at a point stay apart, or walls between them would share an edge.
fn fans(mesh: &Mesh, selected: &BTreeSet<usize>) -> HashMap<Corner, Corner> {
    fn root(parents: &HashMap<Corner, Corner>, mut corner: Corner) -> Corner {
        while parents[&corner] != corner {
            corner = parents[&corner];
        }
        corner
    }
    let owners: HashMap<(u32, u32), usize> =
        selected.iter().flat_map(|&f| mesh.faces[f].edges().map(move |e| (e, f))).collect();
    let corners = selected.iter().flat_map(|&f| mesh.faces[f].verts.iter().map(move |&v| (f, v)));
    let mut parents: HashMap<Corner, Corner> = corners.map(|c| (c, c)).collect();
    for &f in selected {
        for (a, b) in mesh.faces[f].edges() {
            let Some(&other) = owners.get(&(b, a)) else { continue };
            for v in [a, b] {
                let (x, y) = (root(&parents, (f, v)), root(&parents, (other, v)));
                parents.insert(x.max(y), x.min(y));
            }
        }
    }
    parents.keys().map(|&c| (c, root(&parents, c))).collect()
}

/// Moves a face region along its normals and closes the sides.
pub(super) fn extrude(mesh: &Mesh, faces: &[usize], distance: f32) -> Mesh {
    let selected: BTreeSet<usize> = faces.iter().copied().collect();
    let fans = fans(mesh, &selected);
    let mut normals: BTreeMap<Corner, Vec<Vec3>> = BTreeMap::new();
    let mut region_edges = HashSet::new();
    for &f in &selected {
        let normal = mesh.face_normal(f);
        for (a, b) in mesh.faces[f].edges() {
            let list = normals.entry(fans[&(f, a)]).or_default();
            if list.iter().all(|n| n.dot(normal) < 0.999) {
                list.push(normal);
            }
            region_edges.insert((a, b));
        }
    }
    let mut out = mesh.clone();
    let mut moved: HashMap<Corner, u32> = HashMap::new();
    for (&corner, list) in &normals {
        let mean = list.iter().sum::<Vec3>().try_normalize().unwrap_or(list[0]);
        // Keep every adjacent face at the requested distance.
        let stretch = 1.0 / mean.dot(list[0]).max(0.3);
        let new = out.push_vertex(mesh.positions[corner.1 as usize] + mean * distance * stretch);
        moved.insert(corner, new);
    }
    for &f in &selected {
        let slot = mesh.faces[f].slot;
        let raised = |v: u32| moved[&fans[&(f, v)]];
        for (a, b) in mesh.faces[f].edges() {
            if !region_edges.contains(&(b, a)) {
                out.push_face([a, b, raised(b), raised(a)], slot);
            }
            if mesh.sharp.contains(&edge_key(a, b)) {
                out.sharp.insert(edge_key(raised(a), raised(b)));
            }
        }
        out.faces[f].verts.iter_mut().for_each(|v| *v = raised(*v));
    }
    out.drop_unused();
    out
}
/// Shrinks each face towards its center and fills the ring around it.
pub(super) fn inset(mesh: &Mesh, faces: &[usize], amount: f32) -> Mesh {
    let mut out = mesh.clone();
    let factor = 1.0 - amount.clamp(0.01, 0.99);
    for f in faces.iter().copied().collect::<BTreeSet<_>>() {
        let center = mesh.face_center(f);
        let old = &mesh.faces[f].verts;
        let mut new = Vec::with_capacity(old.len());
        for &v in old {
            new.push(out.push_vertex(center + (mesh.positions[v as usize] - center) * factor));
        }
        for i in 0..old.len() {
            let j = (i + 1) % old.len();
            out.push_face([old[i], old[j], new[j], new[i]], mesh.faces[f].slot);
        }
        out.faces[f].verts = new;
    }
    out
}

/// Edges around a region of faces, in the direction of those faces.
pub fn region_border(mesh: &Mesh, faces: &[usize]) -> Vec<(u32, u32)> {
    let selected: BTreeSet<usize> = faces.iter().copied().collect();
    let edges: Vec<_> = selected.iter().flat_map(|&f| mesh.faces[f].edges()).collect();
    let all: HashSet<_> = edges.iter().copied().collect();
    edges.into_iter().filter(|&(a, b)| !all.contains(&(b, a))).collect()
}

/// Moves the border of a face region inwards by a distance and fills the ring around it.
/// A distance without enough room gets smaller.
pub(super) fn inset_region(mesh: &Mesh, faces: &[usize], distance: f32) -> Result<Mesh, String> {
    let border = region_border(mesh, faces);
    if border.is_empty() {
        return Err("these faces have no border; select only a part of the surface".into());
    }
    let owner: HashMap<(u32, u32), usize> =
        faces.iter().flat_map(|&f| mesh.faces[f].edges().map(move |e| (e, f))).collect();
    let fans = fans(mesh, &faces.iter().copied().collect());
    let mut inwards: BTreeMap<Corner, Vec<Vec3>> = BTreeMap::new();
    for &(a, b) in &border {
        let along = (mesh.positions[b as usize] - mesh.positions[a as usize]).normalize_or_zero();
        let inward = mesh.face_normal(owner[&(a, b)]).cross(along);
        for v in [a, b] {
            inwards.entry(fans[&(owner[&(a, b)], v)]).or_default().push(inward);
        }
    }
    let build = |distance: f32| {
        let mut out = mesh.clone();
        let mut moved = HashMap::new();
        for (&corner, list) in &inwards {
            let mean = list.iter().sum::<Vec3>().try_normalize().unwrap_or(list[0]);
            let stretch = 1.0 / mean.dot(list[0]).max(0.3);
            moved.insert(corner, out.push_vertex(mesh.positions[corner.1 as usize] + mean * distance * stretch));
        }
        for &f in faces {
            out.faces[f].verts.iter_mut().for_each(|v| *v = moved.get(&fans[&(f, *v)]).copied().unwrap_or(*v));
        }
        for &(a, b) in &border {
            let face = owner[&(a, b)];
            let inner = |v: u32| moved[&fans[&(face, v)]];
            out.push_face([a, b, inner(b), inner(a)], mesh.faces[face].slot);
        }
        out
    };
    let mut distance = distance.max(0.0);
    for _ in 0..30 {
        let out = build(distance);
        let fits = |f: &usize| {
            let area = out.area_vector(&out.faces[*f].verts).dot(mesh.face_normal(*f));
            area > mesh.area_vector(&mesh.faces[*f].verts).length() * 0.002
        };
        let keeps_direction = |&(a, b): &(u32, u32)| {
            let verts = &out.faces[owner[&(a, b)]].verts;
            let at = mesh.faces[owner[&(a, b)]].verts.iter().position(|&v| v == a).unwrap_or(0);
            let new = out.positions[verts[(at + 1) % verts.len()] as usize] - out.positions[verts[at] as usize];
            new.dot(mesh.positions[b as usize] - mesh.positions[a as usize]) > 0.0
        };
        if faces.iter().all(fits) && border.iter().all(keeps_direction) {
            return Ok(out);
        }
        distance *= 0.8;
    }
    Err("there is no room to inset these faces".into())
}

/// Splits faces into quads; neighbors get the new edge points so the mesh stays closed.
pub(crate) fn subdivide(mesh: &Mesh, faces: &[usize]) -> Mesh {
    let selected: HashSet<usize> = faces.iter().copied().collect();
    let mut out = mesh.without_faces();
    let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
    for (_, face) in mesh.faces.iter().enumerate().filter(|(f, _)| selected.contains(f)) {
        for (a, b) in face.edges() {
            middle
                .entry((a.min(b), a.max(b)))
                .or_insert_with(|| out.push_vertex((mesh.positions[a as usize] + mesh.positions[b as usize]) * 0.5));
        }
    }
    middle.iter().for_each(|(&(a, b), &m)| out.split_sharp(a, b, m));
    let mid = |a: u32, b: u32| middle.get(&(a.min(b), a.max(b))).copied();
    for (f, face) in mesh.faces.iter().enumerate() {
        if !selected.contains(&f) {
            let verts: Vec<u32> = face.edges().flat_map(|(a, b)| std::iter::once(a).chain(mid(a, b))).collect();
            out.faces.push(Face::new(verts, face.slot));
            continue;
        }
        let center = out.push_vertex(mesh.face_center(f));
        let n = face.verts.len();
        for i in 0..n {
            let (prev, v, next) = (face.verts[(i + n - 1) % n], face.verts[i], face.verts[(i + 1) % n]);
            if let (Some(ahead), Some(back)) = (mid(v, next), mid(prev, v)) {
                out.push_face([v, ahead, center, back], face.slot);
            }
        }
    }
    out
}
