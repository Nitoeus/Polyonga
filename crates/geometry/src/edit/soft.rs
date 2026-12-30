use crate::mesh::Mesh;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

/// Vertices that move with the given ones, and how much. The influence spreads along the
/// surface, so a part that is only close in space stays where it is.
pub fn weights(mesh: &Mesh, verts: &[u32], radius: f32) -> Vec<(u32, f32)> {
    let selected: BTreeSet<u32> = verts.iter().copied().collect();
    if radius.is_nan() || radius <= 0.0 {
        return selected.into_iter().map(|v| (v, 1.0)).collect();
    }
    let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); mesh.positions.len()];
    for (a, b) in mesh.faces.iter().flat_map(|f| f.edges()) {
        neighbors[a as usize].push(b);
        neighbors[b as usize].push(a);
    }
    let at = |v: u32| mesh.positions[v as usize];
    // Distances are never negative, so their bits sort like the numbers.
    let mut queue: BinaryHeap<Reverse<(u32, u32, u32)>> = selected.iter().map(|&v| Reverse((0, v, v))).collect();
    let mut nearest: HashMap<u32, f32> = selected.iter().map(|&v| (v, 0.0)).collect();
    while let Some(Reverse((distance, v, source))) = queue.pop() {
        if f32::from_bits(distance) > nearest[&v] {
            continue;
        }
        for &next in &neighbors[v as usize] {
            // Straight to the selected vertex, or edges would make round falloffs angular.
            let distance = at(next).distance(at(source));
            if distance < radius && nearest.get(&next).is_none_or(|known| distance < *known) {
                nearest.insert(next, distance);
                queue.push(Reverse((distance.to_bits(), next, source)));
            }
        }
    }
    let mut out: Vec<(u32, f32)> = nearest
        .into_iter()
        .map(|(v, distance)| {
            let t = distance / radius;
            (v, (1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t))
        })
        .collect();
    out.sort_unstable_by_key(|w| w.0);
    out
}
