use crate::mesh::Mesh;
use crate::sharp::edge_key;
use std::collections::{BTreeSet, HashMap};

/// Cuts off corners at a distance along their edges, or less where the edges are too short.
pub(super) fn cut_corners(mesh: &Mesh, verts: &[u32], width: f32) -> Result<Mesh, String> {
    let selected: BTreeSet<u32> = verts.iter().copied().collect();
    let mut out = mesh.clone();
    // For each corner: the edge after it leads to the edge before it, face by face.
    let mut rings: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
    let mut tangled = BTreeSet::new();
    for face in &mesh.faces {
        let n = face.verts.len();
        for i in (0..n).filter(|&i| selected.contains(&face.verts[i])) {
            let (before, v, after) = (face.verts[(i + n - 1) % n], face.verts[i], face.verts[(i + 1) % n]);
            if rings.entry(v).or_default().insert(after, before).is_some() {
                tangled.insert(v);
            }
        }
    }
    let mut points: HashMap<(u32, u32), u32> = HashMap::new();
    for (&v, ring) in rings.iter().filter(|(v, _)| !tangled.contains(v)) {
        let has_incoming: BTreeSet<u32> = ring.values().copied().collect();
        let start = ring.keys().copied().filter(|x| !has_incoming.contains(x)).min();
        let Some(start) = start.or_else(|| ring.keys().copied().min()) else { continue };
        let mut order = vec![start];
        while let Some(&next) = ring.get(&order[order.len() - 1]).filter(|&&x| x != start) {
            order.push(next);
        }
        let is_whole = order.len() >= ring.len();
        if !is_whole || order.len() < 3 {
            continue;
        }
        let at = mesh.positions[v as usize];
        let ends: Vec<u32> = order
            .iter()
            .map(|&x| {
                let line = mesh.positions[x as usize] - at;
                let room = line.length() * if selected.contains(&x) { 0.475 } else { 0.95 };
                let point = out.push_vertex(at + line.normalize_or_zero() * width.clamp(1e-5, room.max(1e-5)));
                points.insert((v, x), point);
                point
            })
            .collect();
        let slot = mesh.faces.iter().find(|f| f.verts.contains(&v)).map_or(0, |f| f.slot);
        out.push_face(ends, slot);
    }
    if points.is_empty() {
        return Err("these corners cannot be cut".into());
    }
    for (new, face) in out.faces.iter_mut().zip(&mesh.faces) {
        let n = face.verts.len();
        new.verts = (0..n)
            .flat_map(|i| {
                let (before, v, after) = (face.verts[(i + n - 1) % n], face.verts[i], face.verts[(i + 1) % n]);
                match (points.get(&(v, before)), points.get(&(v, after))) {
                    (Some(&a), Some(&b)) => vec![a, b],
                    _ => vec![v],
                }
            })
            .collect();
    }
    let moved = |v: u32, other: u32| points.get(&(v, other)).copied().unwrap_or(v);
    out.sharp = mesh.sharp.iter().map(|&(a, b)| edge_key(moved(a, b), moved(b, a))).collect();
    out.drop_unused();
    Ok(out)
}
