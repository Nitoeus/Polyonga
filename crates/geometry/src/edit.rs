use crate::mesh::{DIRECT_SWATCH, Face, Mesh};
use crate::topology::EdgeMap;
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Direct mesh edits. Indices refer to the mesh before the edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum MeshOp {
    MoveVerts {
        verts: Vec<u32>,
        offset: Vec3,
    },
    /// Scales and rotates (degrees) vertices around their center.
    TransformVerts {
        verts: Vec<u32>,
        #[serde(default = "ones")]
        scale: Vec3,
        #[serde(default)]
        rotation: Vec3,
    },
    MergeVerts {
        verts: Vec<u32>,
    },
    ExtrudeFaces {
        faces: Vec<usize>,
        distance: f32,
    },
    InsetFaces {
        faces: Vec<usize>,
        amount: f32,
    },
    SubdivideFaces {
        faces: Vec<usize>,
    },
    DeleteFaces {
        faces: Vec<usize>,
    },
    FlipFaces {
        faces: Vec<usize>,
    },
    /// Colors faces with a palette swatch.
    PaintFaces {
        faces: Vec<usize>,
        swatch: u16,
    },
    /// Cuts through a strip of quads, starting at an edge; `position` is 0..1 along it.
    LoopCut {
        edge: (u32, u32),
        #[serde(default = "half")]
        position: f32,
    },
}

fn ones() -> Vec3 {
    Vec3::ONE
}

fn half() -> f32 {
    0.5
}

#[derive(Clone, Debug, Default)]
pub struct EditResult {
    pub mesh: Mesh,
    /// Faces and vertices to select after the edit.
    pub faces: Vec<usize>,
    pub verts: Vec<u32>,
}

impl MeshOp {
    pub fn apply(&self, mesh: &Mesh) -> Result<EditResult, String> {
        self.check(mesh)?;
        let mut out = mesh.clone();
        let (mut keep_faces, mut keep_verts) = (Vec::new(), Vec::new());
        match self {
            MeshOp::MoveVerts { verts, offset } => {
                unique(verts).iter().for_each(|&v| out.positions[v as usize] += *offset);
                keep_verts.clone_from(verts);
            }
            MeshOp::TransformVerts { verts, scale, rotation } => {
                let center = center_of(mesh, verts);
                let [x, y, z] = rotation.to_array().map(f32::to_radians);
                let turn = Quat::from_euler(EulerRot::YXZ, y, x, z);
                for v in unique(verts) {
                    let p = &mut out.positions[v as usize];
                    *p = center + turn * ((*p - center) * *scale);
                }
                keep_verts.clone_from(verts);
            }
            MeshOp::MergeVerts { verts } => merge(&mut out, verts),
            MeshOp::ExtrudeFaces { faces, distance } => {
                out = extrude(mesh, faces, *distance);
                keep_faces.clone_from(faces);
            }
            MeshOp::InsetFaces { faces, amount } => {
                out = inset(mesh, faces, *amount);
                keep_faces.clone_from(faces);
            }
            MeshOp::SubdivideFaces { faces } => out = subdivide(mesh, faces),
            MeshOp::DeleteFaces { faces } => {
                let gone: HashSet<_> = faces.iter().copied().collect();
                let mut index = 0..;
                out.faces.retain(|_| index.next().is_some_and(|i: usize| !gone.contains(&i)));
                out.drop_unused();
            }
            MeshOp::FlipFaces { faces } => {
                faces.iter().for_each(|&f| out.faces[f].verts.reverse());
                keep_faces.clone_from(faces);
            }
            MeshOp::PaintFaces { faces, swatch } => {
                faces.iter().for_each(|&f| out.faces[f].slot = DIRECT_SWATCH | swatch);
                keep_faces.clone_from(faces);
            }
            MeshOp::LoopCut { edge, position } => out = loop_cut(mesh, *edge, position.clamp(0.02, 0.98))?,
        }
        Ok(EditResult { mesh: out, faces: keep_faces, verts: keep_verts })
    }

    fn check(&self, mesh: &Mesh) -> Result<(), String> {
        let (verts, faces): (&[u32], &[usize]) = match self {
            MeshOp::MoveVerts { verts, .. } | MeshOp::TransformVerts { verts, .. } | MeshOp::MergeVerts { verts } => {
                (verts, &[])
            }
            MeshOp::ExtrudeFaces { faces, .. }
            | MeshOp::InsetFaces { faces, .. }
            | MeshOp::SubdivideFaces { faces }
            | MeshOp::DeleteFaces { faces }
            | MeshOp::FlipFaces { faces }
            | MeshOp::PaintFaces { faces, .. } => (&[], faces),
            MeshOp::LoopCut { .. } => (&[], &[]),
        };
        if verts.iter().any(|&v| v as usize >= mesh.positions.len()) {
            return Err(format!("vertex index out of range (mesh has {})", mesh.positions.len()));
        }
        if faces.iter().any(|&f| f >= mesh.faces.len()) {
            return Err(format!("face index out of range (mesh has {})", mesh.faces.len()));
        }
        Ok(())
    }
}

fn unique(verts: &[u32]) -> BTreeSet<u32> {
    verts.iter().copied().collect()
}

pub fn center_of(mesh: &Mesh, verts: &[u32]) -> Vec3 {
    let set = unique(verts);
    set.iter().map(|&v| mesh.positions[v as usize]).sum::<Vec3>() / set.len().max(1) as f32
}

fn merge(mesh: &mut Mesh, verts: &[u32]) {
    let set = unique(verts);
    let Some(&first) = set.first() else { return };
    mesh.positions[first as usize] = center_of(mesh, verts);
    for face in &mut mesh.faces {
        face.verts.iter_mut().filter(|v| set.contains(v)).for_each(|v| *v = first);
    }
    mesh.drop_degenerate();
}

/// Moves a face region along its normals and closes the sides.
fn extrude(mesh: &Mesh, faces: &[usize], distance: f32) -> Mesh {
    let selected: BTreeSet<usize> = faces.iter().copied().collect();
    let mut normals: BTreeMap<u32, Vec<Vec3>> = BTreeMap::new();
    let mut region_edges = HashSet::new();
    for &f in &selected {
        let normal = mesh.face_normal(f);
        for (a, b) in mesh.faces[f].edges() {
            let list = normals.entry(a).or_default();
            if list.iter().all(|n| n.dot(normal) < 0.999) {
                list.push(normal);
            }
            region_edges.insert((a, b));
        }
    }
    let mut out = mesh.clone();
    let mut moved: HashMap<u32, u32> = HashMap::new();
    for (&v, list) in &normals {
        let mean = list.iter().sum::<Vec3>().try_normalize().unwrap_or(list[0]);
        // Keep every adjacent face at the requested distance.
        let stretch = 1.0 / mean.dot(list[0]).max(0.3);
        let new = out.push_vertex(mesh.positions[v as usize] + mean * distance * stretch);
        moved.insert(v, new);
    }
    for &f in &selected {
        let slot = mesh.faces[f].slot;
        for (a, b) in mesh.faces[f].edges() {
            if !region_edges.contains(&(b, a)) {
                out.push_face([a, b, moved[&b], moved[&a]], slot);
            }
        }
        out.faces[f].verts.iter_mut().for_each(|v| *v = moved[v]);
    }
    out.drop_unused();
    out
}

/// Shrinks each face towards its center and fills the ring around it.
fn inset(mesh: &Mesh, faces: &[usize], amount: f32) -> Mesh {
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

/// Splits faces into quads; neighbors get the new edge points so the mesh stays closed.
pub(crate) fn subdivide(mesh: &Mesh, faces: &[usize]) -> Mesh {
    let selected: HashSet<usize> = faces.iter().copied().collect();
    let mut out = Mesh { positions: mesh.positions.clone(), faces: Vec::new() };
    let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
    for (_, face) in mesh.faces.iter().enumerate().filter(|(f, _)| selected.contains(f)) {
        for (a, b) in face.edges() {
            middle
                .entry((a.min(b), a.max(b)))
                .or_insert_with(|| out.push_vertex((mesh.positions[a as usize] + mesh.positions[b as usize]) * 0.5));
        }
    }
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

fn loop_cut(mesh: &Mesh, edge: (u32, u32), position: f32) -> Result<Mesh, String> {
    let map = EdgeMap::new(mesh);
    if map.face(edge.0, edge.1).is_none() && map.face(edge.1, edge.0).is_none() {
        return Err("the edge does not exist".into());
    }
    let (cuts, strip) = quad_strip(mesh, &map, edge);
    let mut out = Mesh { positions: mesh.positions.clone(), faces: Vec::new() };
    let mut points: HashMap<(u32, u32), u32> = HashMap::new();
    for (a, b) in cuts {
        points
            .entry((a.min(b), a.max(b)))
            .or_insert_with(|| out.push_vertex(mesh.positions[a as usize].lerp(mesh.positions[b as usize], position)));
    }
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
