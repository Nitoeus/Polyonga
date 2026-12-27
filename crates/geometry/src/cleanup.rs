use crate::mesh::Mesh;
use std::collections::{HashMap, HashSet};

type Edge = (u32, u32);

/// Inserts vertices that lie on an open edge into that edge, so neighbors share it.
pub fn fix_t_junctions(mesh: &mut Mesh, tolerance: f32) {
    for _ in 0..3 {
        let edges: HashSet<Edge> = mesh.faces.iter().flat_map(|f| f.edges()).collect();
        let open: HashSet<Edge> = edges.iter().copied().filter(|&(a, b)| !edges.contains(&(b, a))).collect();
        if open.is_empty() {
            return;
        }
        let mut candidates: Vec<u32> = open.iter().flat_map(|&(a, b)| [a, b]).collect();
        candidates.sort_unstable();
        candidates.dedup();
        for face in &mut mesh.faces {
            if !face.edges().any(|e| open.contains(&e)) {
                continue;
            }
            let mut verts = Vec::with_capacity(face.verts.len() + 2);
            for (a, b) in face.edges() {
                verts.push(a);
                if open.contains(&(a, b)) {
                    verts.extend(points_on_edge(&mesh.positions, &candidates, (a, b), tolerance));
                }
            }
            face.verts = verts;
        }
        mesh.drop_degenerate();
    }
}

fn points_on_edge(positions: &[glam::Vec3], candidates: &[u32], (a, b): Edge, tolerance: f32) -> Vec<u32> {
    let start = positions[a as usize];
    let (dir, length) = (positions[b as usize] - start).normalize_and_length();
    let mut hits: Vec<(f32, u32)> = candidates
        .iter()
        .filter(|&&v| v != a && v != b)
        .filter_map(|&v| {
            let d = positions[v as usize] - start;
            let t = d.dot(dir);
            let on_edge = t > tolerance * 0.2 && t < length - tolerance * 0.2 && (d - dir * t).length() < tolerance;
            on_edge.then_some((t, v))
        })
        .collect();
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    hits.into_iter().map(|h| h.1).collect()
}

/// Closes the hair-thin gaps that rounding leaves between fragments. Real holes stay open.
pub fn fill_slivers(mesh: &mut Mesh, tolerance: f32) {
    let edges: HashSet<Edge> = mesh.faces.iter().flat_map(|f| f.edges()).collect();
    // A fill runs opposite to the faces around the gap.
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(a, b) in edges.iter().filter(|&&(a, b)| !edges.contains(&(b, a))) {
        next.entry(b).or_default().push(a);
    }
    next.values_mut().for_each(|v| v.sort_unstable());
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        while let Some(mut current) = next.get_mut(&start).and_then(Vec::pop) {
            let mut verts = vec![start];
            while current != start {
                verts.push(current);
                let Some(following) = next.get_mut(&current).and_then(Vec::pop) else { break };
                current = following;
            }
            let point = |i: usize| mesh.positions[verts[i % verts.len()] as usize];
            let perimeter: f32 = (0..verts.len()).map(|i| point(i).distance(point(i + 1))).sum();
            let is_sliver = mesh.area_vector(&verts).length() < perimeter * tolerance * 4.0;
            if current == start && verts.len() >= 3 && is_sliver {
                mesh.push_face(verts, 0);
            }
        }
    }
}

/// Joins neighboring faces that lie in one plane and share a color, then removes
/// vertices that are no longer needed. Undoes the fragmentation left by booleans.
pub fn dissolve_coplanar(mesh: &mut Mesh) {
    let normals: Vec<_> = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
    let mut owner: HashMap<Edge, usize> = HashMap::new();
    for (i, face) in mesh.faces.iter().enumerate() {
        owner.extend(face.edges().map(|e| (e, i)));
    }
    let mut queue: Vec<usize> = (0..mesh.faces.len()).collect();
    while let Some(f) = queue.pop() {
        let edges: Vec<Edge> = mesh.faces[f].edges().collect();
        for (a, b) in edges {
            let Some(&g) = owner.get(&(b, a)) else { continue };
            if g == f || mesh.faces[f].slot != mesh.faces[g].slot || normals[f].dot(normals[g]) < 0.99999 {
                continue;
            }
            let Some(merged) = join_loops(&mesh.faces[f].verts, &mesh.faces[g].verts) else { continue };
            for edge in mesh.faces[f].edges().chain(mesh.faces[g].edges()) {
                owner.remove(&edge);
            }
            mesh.faces[g].verts.clear();
            mesh.faces[f].verts = merged;
            owner.extend(mesh.faces[f].edges().map(|e| (e, f)));
            queue.push(f);
            break;
        }
    }
    mesh.faces.retain(|f| !f.verts.is_empty());
    remove_straight_vertices(mesh);
    mesh.drop_unused();
}

/// Union of two loops with opposite shared edges; `None` unless the result is one simple loop.
fn join_loops(a: &[u32], b: &[u32]) -> Option<Vec<u32>> {
    let edges = |l: &[u32]| (0..l.len()).map(|i| (l[i], l[(i + 1) % l.len()])).collect::<HashSet<Edge>>();
    let (ea, eb) = (edges(a), edges(b));
    let mut next: HashMap<u32, u32> = HashMap::new();
    for (own, other) in [(&ea, &eb), (&eb, &ea)] {
        for &(x, y) in own.iter().filter(|(x, y)| !other.contains(&(*y, *x))) {
            if next.insert(x, y).is_some() {
                return None;
            }
        }
    }
    let start = *next.keys().min()?;
    let mut out = vec![start];
    let mut current = *next.get(&start)?;
    while current != start {
        out.push(current);
        if out.len() > next.len() {
            return None;
        }
        current = *next.get(&current)?;
    }
    (out.len() == next.len() && out.len() >= 3).then_some(out)
}

/// Removes vertices that sit on a straight line in both faces that use them.
fn remove_straight_vertices(mesh: &mut Mesh) {
    let mut users: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, face) in mesh.faces.iter().enumerate() {
        for &v in &face.verts {
            users.entry(v).or_default().push(i);
        }
    }
    let mut vertices: Vec<_> = users.into_iter().filter(|(_, faces)| faces.len() == 2).collect();
    vertices.sort_unstable_by_key(|v| v.0);
    for (v, faces) in vertices {
        let straight = |&f: &usize| {
            let verts = &mesh.faces[f].verts;
            let n = verts.len();
            let Some(i) = verts.iter().position(|&x| x == v) else { return false };
            let [a, b, c] = [verts[(i + n - 1) % n], v, verts[(i + 1) % n]].map(|x| mesh.positions[x as usize]);
            n > 3 && (b - a).normalize_or_zero().dot((c - b).normalize_or_zero()) > 0.999_999
        };
        if faces.iter().all(straight) {
            faces.iter().for_each(|&f| mesh.faces[f].verts.retain(|&x| x != v));
        }
    }
}
