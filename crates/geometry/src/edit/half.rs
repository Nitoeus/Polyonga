//! Replacing one half of a mesh by the mirrored other half.

use crate::mesh::{Face, Mesh};
use crate::sharp::edge_key;
use crate::symmetry::Plane;
use crate::triangulate::triangulate;
use std::collections::HashMap;

/// Keeps what lies above the plane, or below it, and adds its mirror image.
pub(super) fn mirror_half(mesh: &Mesh, plane: Plane, positive: bool) -> Result<Mesh, String> {
    let near = mesh.bounds().size().max_element() * 1e-5;
    let sign = if positive { 1.0 } else { -1.0 };
    let mut out = mesh.without_faces();
    // Distance into the kept half; exactly zero on the plane.
    let mut depth: Vec<f32> = mesh.positions.iter().map(|&p| plane.side(p) * sign).collect();
    for (p, depth) in out.positions.iter_mut().zip(&mut depth) {
        if depth.abs() <= near {
            *depth = 0.0;
            p[plane.axis as usize] = plane.at;
        }
    }
    let mut cuts: HashMap<(u32, u32), u32> = HashMap::new();
    for face in &mesh.faces {
        // Faces inside the plane would end up in the middle of the model.
        if face.verts.iter().all(|&v| depth[v as usize] <= 0.0) {
            continue;
        }
        let signs: Vec<bool> =
            face.verts.iter().map(|&v| depth[v as usize]).filter(|d| *d != 0.0).map(|d| d > 0.0).collect();
        let changes = (0..signs.len()).filter(|&i| signs[i] != signs[(i + 1) % signs.len()]).count();
        // A face that crosses the plane more than twice falls apart into several.
        let parts = if changes > 2 {
            triangulate(mesh, &face.verts).into_iter().map(Vec::from).collect()
        } else {
            vec![face.verts.clone()]
        };
        for part in parts {
            let mut kept = Vec::with_capacity(part.len() + 1);
            for (a, b) in Face::new(part, face.slot).edges() {
                let (from, to) = (depth[a as usize], depth[b as usize]);
                if from >= 0.0 {
                    kept.push(a);
                }
                if from * to < 0.0 {
                    let (a, b) = edge_key(a, b);
                    kept.push(*cuts.entry((a, b)).or_insert_with(|| {
                        let (from, to) = (depth[a as usize], depth[b as usize]);
                        let mut p = mesh.positions[a as usize].lerp(mesh.positions[b as usize], from / (from - to));
                        p[plane.axis as usize] = plane.at;
                        out.push_vertex(p)
                    }));
                }
            }
            if kept.len() > 2 && kept.iter().any(|&v| depth.get(v as usize).is_some_and(|d| *d > 0.0)) {
                out.faces.push(Face::new(kept, face.slot));
            }
        }
    }
    if out.faces.is_empty() {
        return Err("there is nothing on this side of the middle".into());
    }
    cuts.iter().for_each(|(&(a, b), &middle)| out.split_sharp(a, b, middle));
    depth.resize(out.positions.len(), 0.0);

    let mut twins: Vec<u32> = (0..out.positions.len() as u32).collect();
    for v in 0..depth.len() {
        if depth[v] > 0.0 {
            twins[v] = out.push_vertex(plane.mirror(out.positions[v]));
        }
    }
    let other = |v: &u32| twins[*v as usize];
    let faces: Vec<Face> =
        out.faces.iter().map(|f| Face::new(f.verts.iter().rev().map(other).collect::<Vec<_>>(), f.slot)).collect();
    out.faces.extend(faces);
    let is_kept = |v: &u32| depth[*v as usize] >= 0.0;
    let sharp: Vec<_> = out.sharp.iter().filter(|(a, b)| is_kept(a) && is_kept(b)).copied().collect();
    out.sharp = sharp.iter().flat_map(|(a, b)| [(*a, *b), edge_key(other(a), other(b))]).collect();
    out.drop_unused();
    Ok(out)
}
