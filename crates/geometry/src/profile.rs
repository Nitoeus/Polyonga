use crate::mesh::Mesh;
use crate::primitives::{BOTTOM, SIDE, TOP, ring};
use crate::triangulate::signed_area;
use glam::{Quat, Vec2, Vec3};

/// Removes repeated points and makes the outline counter-clockwise.
fn clean_outline(points: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = points.iter().copied().filter(|p| p.is_finite()).collect();
    out.dedup_by(|a, b| a.distance(*b) < 1e-4);
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-4 {
        out.pop();
    }
    if signed_area(&out) < 0.0 {
        out.reverse();
    }
    out
}

/// Extrudes an XY outline along Z, centered on z = 0. Side faces that point up or
/// down get their own slots so roofs and floors can be colored separately.
pub fn extrude(points: &[Vec2], depth: f32, taper: f32) -> Mesh {
    let outline = clean_outline(points);
    let mut mesh = Mesh::default();
    if outline.len() < 3 {
        return mesh;
    }
    let n = outline.len() as u32;
    let center = outline.iter().sum::<Vec2>() / n as f32;
    let half = depth * 0.5;
    mesh.positions.extend(outline.iter().map(|p| p.extend(-half)));
    let taper = taper.max(0.001);
    mesh.positions.extend(outline.iter().map(|p| (center + (*p - center) * taper).extend(half)));
    mesh.push_face((0..n).rev().collect::<Vec<_>>(), SIDE);
    mesh.push_face((n..n * 2).collect::<Vec<_>>(), SIDE);
    for i in 0..n {
        let j = (i + 1) % n;
        let edge = (outline[j as usize] - outline[i as usize]).normalize_or_zero();
        // Outward normal of a counter-clockwise edge is (dy, -dx).
        let slot = if -edge.x > 0.7 {
            TOP
        } else if -edge.x < -0.7 {
            BOTTOM
        } else {
            SIDE
        };
        mesh.push_face([i, j, j + n, i + n], slot);
    }
    mesh
}

/// Turns (radius, height) points around Y. Points on the axis become single vertices
/// and open ends are closed with caps.
pub fn lathe(points: &[Vec2], segments: u32) -> Mesh {
    let mut outline: Vec<Vec2> =
        points.iter().filter(|p| p.is_finite()).map(|p| Vec2::new(p.x.max(0.0), p.y)).collect();
    outline.dedup_by(|a, b| a.distance(*b) < 1e-4);
    let mut mesh = Mesh::default();
    if outline.len() < 2 {
        return mesh;
    }
    let on_axis = |p: Vec2| p.x < 1e-4;
    let mut rows: Vec<(u32, bool)> = Vec::new();
    for &p in &outline {
        let start = mesh.positions.len() as u32;
        if on_axis(p) {
            mesh.push_vertex(Vec3::Y * p.y);
        } else {
            mesh.positions.extend(ring(segments, p.x, p.y));
        }
        rows.push((start, on_axis(p)));
    }
    for pair in rows.windows(2) {
        let ((a, a_point), (b, b_point)) = (pair[0], pair[1]);
        if a_point && b_point {
            continue;
        }
        for i in 0..segments {
            let j = (i + 1) % segments;
            match (a_point, b_point) {
                (true, _) => mesh.push_face([a, b + j, b + i], 0),
                (_, true) => mesh.push_face([a + i, a + j, b], 0),
                _ => mesh.push_face([a + i, a + j, b + j, b + i], 0),
            }
        }
    }
    let (first, first_point) = rows[0];
    let (last, last_point) = rows[rows.len() - 1];
    if !first_point {
        mesh.push_face((first..first + segments).rev().collect::<Vec<_>>(), 0);
    }
    if !last_point {
        mesh.push_face((last..last + segments).collect::<Vec<_>>(), 0);
    }
    mesh.drop_unused();
    if mesh.volume() < 0.0 {
        mesh.flip();
    }
    mesh
}

/// Sweeps a round section along a path, tapering from `radius` to `end_radius`.
pub fn pipe(points: &[Vec3], radius: f32, end_radius: f32, sides: u32) -> Mesh {
    let mut path: Vec<Vec3> = points.iter().copied().filter(|p| p.is_finite()).collect();
    path.dedup_by(|a, b| a.distance(*b) < 1e-4);
    let mut mesh = Mesh::default();
    if path.len() < 2 {
        return mesh;
    }
    let last = path.len() - 1;
    let dir = |i: usize| (path[i + 1] - path[i]).normalize();
    let mut frame = Quat::from_rotation_arc(Vec3::Y, dir(0));
    for (i, &point) in path.iter().enumerate() {
        let (before, after) = (dir(i.saturating_sub(1).min(last - 1)), dir(i.min(last - 1)));
        if i > 0 {
            frame = Quat::from_rotation_arc(before, after) * frame;
        }
        // Miter: tilt the section into the bend and stretch it so the pipe keeps its width.
        let tangent = (before + after).try_normalize().unwrap_or(after);
        let bend = (before - after).try_normalize();
        let stretch = 1.0 / tangent.dot(after).max(0.35);
        let section = Quat::from_rotation_arc(after, tangent) * frame;
        let r = (radius + (end_radius - radius) * i as f32 / last as f32).max(0.001);
        for p in ring(sides, r, 0.0) {
            let mut offset = section * p;
            if let Some(bend) = bend {
                offset += bend * offset.dot(bend) * (stretch - 1.0);
            }
            mesh.push_vertex(point + offset);
        }
    }
    for i in 0..last as u32 {
        let (a, b) = (i * sides, (i + 1) * sides);
        for j in 0..sides {
            let k = (j + 1) % sides;
            mesh.push_face([a + j, a + k, b + k, b + j], 0);
        }
    }
    mesh.push_face((0..sides).rev().collect::<Vec<_>>(), 0);
    let end = last as u32 * sides;
    mesh.push_face((end..end + sides).collect::<Vec<_>>(), 0);
    mesh
}
