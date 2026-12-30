use super::fan::Fan;
use super::links::Links;
use crate::mesh::{Face, Mesh};
use glam::Vec3;

/// Points between `from` and `to` on the arc whose tangents meet in `tip`.
fn arc(from: Vec3, tip: Vec3, to: Vec3, steps: usize) -> impl Iterator<Item = Vec3> {
    let half = (tip - from).angle_between(to - tip) * 0.5;
    (1..steps).map(move |i| {
        let t = i as f32 / steps as f32;
        if !(1e-3..1.55).contains(&half) {
            return from.lerp(to, t);
        }
        // Weights of a circle, which any other pair of tangents only stretches.
        let a = (t * 2.0 - 1.0) * half;
        let bulge = (a.cos() - half.cos()) / (1.0 / half.cos() - half.cos());
        let side = a.sin() / half.sin();
        let rest = 1.0 - bulge;
        from * ((rest - side) * 0.5) + to * ((rest + side) * 0.5) + tip * bulge
    })
}

pub(super) fn line(from: u32, tip: Vec3, to: u32, steps: usize, positions: &mut Vec<Vec3>) -> Vec<u32> {
    let points: Vec<Vec3> = arc(positions[from as usize], tip, positions[to as usize], steps).collect();
    let mut verts = vec![from];
    for p in points {
        positions.push(p);
        verts.push((positions.len() - 1) as u32);
    }
    verts.push(to);
    verts
}

/// Rows of vertices across each sharp edge of a fan, from every sector to the next one.
pub fn profiles(
    mesh: &Mesh,
    links: &Links,
    fan: &Fan,
    corners: &[u32],
    rounds: usize,
    out: &mut Mesh,
) -> Vec<Vec<u32>> {
    let origin = mesh.positions[fan.vertex as usize];
    if corners.len() == 2 {
        // Both edges share one row, which is why it bends around the vertex itself.
        let there = line(corners[0], origin, corners[1], rounds, &mut out.positions);
        if !fan.is_closed {
            return vec![there];
        }
        let back = there.iter().rev().copied().collect();
        return vec![there, back];
    }
    let n = corners.len();
    (0..n)
        .map(|i| {
            let (from, to) = (corners[i], corners[(i + 1) % n]);
            // The edge between two sectors starts at the last face of the first one.
            let last = fan.sectors[i].faces.last().map(|&f| &mesh.faces[f].verts);
            let other = last.and_then(|verts| {
                let at = verts.iter().position(|&v| v == fan.vertex)?;
                Some(verts[(at + verts.len() - 1) % verts.len()])
            });
            debug_assert!(other.is_some_and(|o| Some(links.id(fan.vertex, o)) == fan.sectors[i].end));
            let along = other.map_or(Vec3::ZERO, |o| (mesh.positions[o as usize] - origin).normalize_or_zero());
            // The end that is farther along the edge, or rows would cross each other at concave corners.
            let at = |v: u32| (out.positions[v as usize] - origin).dot(along);
            let tip = origin + along * at(from).max(at(to));
            line(from, tip, to, rounds, &mut out.positions)
        })
        .collect()
}

/// Closes the hole at a corner whose border runs along `sides`.
pub fn fill(mesh: &Mesh, fan: &Fan, sides: &[Vec<u32>], slot: u16, positions: &mut Vec<Vec3>, faces: &mut Vec<Face>) {
    let rounds = sides[0].len() - 1;
    if rounds == 1 {
        faces.push(Face::new(sides.iter().map(|s| s[0]).collect::<Vec<_>>(), slot));
        return;
    }
    if let [a, b, c] = sides {
        return triangle([a, b, c], slot, positions, faces);
    }
    // Other corners get a middle point where a ball that touches all faces would have it.
    let origin = mesh.positions[fan.vertex as usize];
    let axis = fan.sectors.iter().map(|s| s.normal).sum::<Vec3>().normalize_or_zero();
    let count = sides.len() as f32;
    let cos = (fan.sectors.iter().map(|s| s.normal.dot(axis)).sum::<f32>() / count).max(0.0);
    let mean = sides.iter().map(|s| positions[s[0] as usize]).sum::<Vec3>() / count;
    let middle = mean.lerp(origin, cos / (1.0 + cos));
    positions.push(middle);
    let center = (positions.len() - 1) as u32;
    let spokes: Vec<Vec<u32>> = sides
        .iter()
        .map(|side| {
            let from = positions[side[0] as usize];
            let (rise, full) = ((middle - from).dot(axis), (origin - from).dot(axis));
            let t = if full.abs() > 1e-6 { (rise / full).clamp(0.0, 1.0) } else { 0.5 };
            line(side[0], from.lerp(origin, t), center, rounds, positions)
        })
        .collect();
    for (i, side) in sides.iter().enumerate() {
        let back = &spokes[(i + 1) % spokes.len()];
        let out: Vec<u32> = spokes[i].iter().rev().copied().collect();
        triangle([&out, side, back], slot, positions, faces);
    }
}

/// Curved triangle between three rows of vertices that follow each other.
fn triangle(sides: [&Vec<u32>; 3], slot: u16, positions: &mut Vec<Vec3>, faces: &mut Vec<Face>) {
    let [ab, bc, ca] = sides;
    let n = ab.len() - 1;
    let start = positions.len() as u32;
    for j in 1..n {
        for i in 1..n - j {
            let k = n - i - j;
            let at = |side: &[u32], i: usize| positions[side[i] as usize];
            let near_a = at(ab, i) + at(ca, n - j) - at(ab, 0);
            let near_b = at(bc, j) + at(ab, n - k) - at(bc, 0);
            let near_c = at(ca, k) + at(bc, n - i) - at(ca, 0);
            positions.push((near_a * k as f32 + near_b * i as f32 + near_c * j as f32) / n as f32);
        }
    }
    let mut row_starts = vec![start; n + 1];
    for j in 1..n {
        row_starts[j + 1] = row_starts[j] + (n - j - 1) as u32;
    }
    let vertex = |i: usize, j: usize| {
        if j == 0 {
            ab[i]
        } else if i == 0 {
            ca[n - j]
        } else if i + j == n {
            bc[j]
        } else {
            row_starts[j] + i as u32 - 1
        }
    };
    for j in 0..n {
        for i in 0..n - j {
            faces.push(Face::new([vertex(i, j), vertex(i + 1, j), vertex(i, j + 1)], slot));
            if i + j + 1 < n {
                faces.push(Face::new([vertex(i + 1, j), vertex(i + 1, j + 1), vertex(i, j + 1)], slot));
            }
        }
    }
}
