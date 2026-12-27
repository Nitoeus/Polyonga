use crate::mesh::Mesh;
use crate::primitives::{BOTTOM, SIDE, TOP, unit_icosphere};
use crate::profile::extrude;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Ramp that rises towards -Z.
pub fn wedge(size: Vec3) -> Mesh {
    let (x, z) = (size.x * 0.5, size.z * 0.5);
    let mut mesh = Mesh::default();
    for p in [[-x, 0.0, -z], [x, 0.0, -z], [x, 0.0, z], [-x, 0.0, z], [-x, size.y, -z], [x, size.y, -z]] {
        mesh.push_vertex(p.into());
    }
    mesh.push_face([0, 1, 2, 3], BOTTOM);
    mesh.push_face([4, 3, 2, 5], TOP);
    mesh.push_face([0, 4, 5, 1], SIDE);
    mesh.push_face([1, 5, 2], SIDE);
    mesh.push_face([0, 3, 4], SIDE);
    mesh
}

/// Roof with its ridge along Z. Slots: slopes, gable ends, underside.
pub fn roof(size: Vec3, ridge: f32) -> Mesh {
    let (x, z) = (size.x * 0.5, size.z * 0.5);
    let r = z * ridge;
    let mut mesh = Mesh::default();
    for p in [[-x, 0.0, -z], [x, 0.0, -z], [x, 0.0, z], [-x, 0.0, z], [0.0, size.y, -r], [0.0, size.y, r]] {
        mesh.push_vertex(p.into());
    }
    let ends = if ridge > 0.99 { 1 } else { 0 };
    mesh.push_face([0, 1, 2, 3], 2);
    mesh.push_face([1, 4, 5, 2], 0);
    mesh.push_face([3, 5, 4, 0], 0);
    mesh.push_face([0, 4, 1], ends);
    mesh.push_face([2, 5, 3], ends);
    if ridge < 0.01 {
        mesh.weld(1e-3);
    }
    mesh
}

/// Solid stairs that rise towards -Z.
pub fn stairs(size: Vec3, steps: u32) -> Mesh {
    let (rise, run) = (size.y / steps as f32, size.z / steps as f32);
    let half = size.x * 0.5;
    let mut outline = vec![Vec2::new(-size.z * 0.5, 0.0), Vec2::new(size.z * 0.5, 0.0)];
    for i in 0..steps {
        let z = size.z * 0.5 - run * i as f32;
        outline.push(Vec2::new(z, rise * (i + 1) as f32));
        outline.push(Vec2::new(z - run, rise * (i + 1) as f32));
    }
    let mut mesh = extrude(&outline, half * 2.0, 1.0);
    // Outline X becomes Z: a proper rotation around Y.
    mesh.positions.iter_mut().for_each(|p| *p = Vec3::new(-p.z, p.y, p.x));
    mesh
}

/// Wall with a round-topped opening.
pub fn arch(size: Vec3, thickness: f32, segments: u32) -> Mesh {
    let half = size.x * 0.5;
    // Not `clamp`, which panics for tiny shapes, where the upper limit is the smaller one.
    let t = thickness.max(0.01).min(half * 0.95);
    let radius = half - t;
    let spring = (size.y - t - radius).max(0.0);
    let rise = (size.y - t - spring).max(0.01);
    let mut outline = vec![
        Vec2::new(half, 0.0),
        Vec2::new(half, size.y),
        Vec2::new(-half, size.y),
        Vec2::new(-half, 0.0),
        Vec2::new(-radius, 0.0),
    ];
    for i in 0..=segments {
        let a = PI * (1.0 - i as f32 / segments as f32);
        outline.push(Vec2::new(a.cos() * radius, spring + a.sin() * rise));
    }
    outline.push(Vec2::new(radius, 0.0));
    extrude(&outline, size.z, 1.0)
}

/// Icosphere pushed in and out by seeded noise, resting flat on the ground.
pub fn rock(radius: f32, detail: u32, roughness: f32, seed: u32) -> Mesh {
    let mut mesh = unit_icosphere(detail);
    for (i, p) in mesh.positions.iter_mut().enumerate() {
        *p *= radius * (1.0 - roughness * hash(i as u32, seed));
    }
    let bounds = mesh.bounds();
    let floor = bounds.min.y + bounds.size().y * 0.12;
    mesh.positions.iter_mut().for_each(|p| p.y = p.y.max(floor) - floor);
    mesh.weld(radius * 1e-3);
    mesh
}

/// Repeatable pseudo-random value in 0..1.
pub fn hash(i: u32, seed: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Gear standing on y = 0 with an optional round hole through the middle.
pub fn gear(radius: f32, height: f32, teeth: u32, depth: f32, hole: f32) -> Mesh {
    let root = radius - depth.max(0.001).min(radius * 0.6);
    let hole = hole.min(root * 0.9);
    let count = teeth * 4;
    let point = |i: u32, r: f32, y: f32| {
        let a = (i as f32 + 0.5) / count as f32 * TAU;
        Vec3::new(a.sin() * r, y, a.cos() * r)
    };
    let outer = |i: u32| if i % 4 < 2 { radius } else { root };
    let mut mesh = Mesh::default();
    let hollow = hole > 0.005;
    for (y, inner) in [(0.0, false), (height, false), (height, true), (0.0, true)] {
        if inner && !hollow {
            continue;
        }
        (0..count).for_each(|i| {
            mesh.push_vertex(point(i, if inner { hole } else { outer(i) }, y));
        });
    }
    let bands: &[(u32, u16)] = if hollow { &[(0, SIDE), (1, TOP), (2, SIDE), (3, BOTTOM)] } else { &[(0, SIDE)] };
    for i in 0..count {
        let j = (i + 1) % count;
        for &(band, slot) in bands {
            let (a, b) = (band * count, (band + 1) % 4 * count);
            mesh.push_face([a + i, a + j, b + j, b + i], slot);
        }
    }
    if !hollow {
        mesh.push_face((0..count).rev().collect::<Vec<_>>(), BOTTOM);
        mesh.push_face((count..count * 2).collect::<Vec<_>>(), TOP);
    }
    mesh
}
