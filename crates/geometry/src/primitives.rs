use crate::mesh::Mesh;
use crate::profile::lathe;
use glam::{Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Slots shared by box-like shapes.
pub const SIDE: u16 = 0;
pub const TOP: u16 = 1;
pub const BOTTOM: u16 = 2;

pub fn cuboid(size: Vec3) -> Mesh {
    let h = Vec3::new(size.x * 0.5, size.y, size.z * 0.5);
    let mut mesh = Mesh::default();
    for y in [0.0, h.y] {
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            mesh.push_vertex(Vec3::new(x * h.x, y, z * h.z));
        }
    }
    mesh.push_face([0, 1, 2, 3], BOTTOM);
    mesh.push_face([7, 6, 5, 4], TOP);
    for i in 0..4 {
        let j = (i + 1) % 4;
        mesh.push_face([i, i + 4, j + 4, j], SIDE);
    }
    mesh
}

/// Ring of `sides` points; the first side faces +Z so low side counts look aligned.
pub(crate) fn ring(sides: u32, radius: f32, y: f32) -> impl Iterator<Item = Vec3> {
    (0..sides).map(move |i| {
        let a = (i as f32 + 0.5) / sides as f32 * TAU;
        Vec3::new(a.sin() * radius, y, a.cos() * radius)
    })
}

pub fn cylinder(radius: f32, top_radius: f32, height: f32, sides: u32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.positions.extend(ring(sides, radius, 0.0));
    let is_cone = top_radius < 1e-4;
    if is_cone {
        mesh.push_vertex(Vec3::Y * height);
    } else {
        mesh.positions.extend(ring(sides, top_radius, height));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        if is_cone {
            mesh.push_face([i, j, sides], SIDE);
        } else {
            mesh.push_face([i, j, j + sides, i + sides], SIDE);
        }
    }
    if !is_cone {
        mesh.push_face((sides..sides * 2).collect::<Vec<_>>(), TOP);
    }
    mesh.push_face((0..sides).rev().collect::<Vec<_>>(), BOTTOM);
    mesh
}

pub fn tube(radius: f32, thickness: f32, height: f32, sides: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let inner = radius - thickness;
    for (r, y) in [(radius, 0.0), (radius, height), (inner, height), (inner, 0.0)] {
        mesh.positions.extend(ring(sides, r, y));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        for (band, slot) in [(0, SIDE), (1, TOP), (2, SIDE), (3, BOTTOM)] {
            let (a, b) = (band * sides, (band + 1) % 4 * sides);
            mesh.push_face([a + i, a + j, b + j, b + i], slot);
        }
    }
    mesh
}

pub fn sphere(radius: f32, segments: u32, rings: u32, coverage: f32) -> Mesh {
    // From the lowest latitude up to the north pole.
    let sweep = PI * coverage;
    let mut points = Vec::new();
    if coverage < 0.999 {
        points.push(Vec2::ZERO);
    }
    let base = sweep.cos() * radius;
    for i in 0..=rings {
        let a = sweep * (1.0 - i as f32 / rings as f32);
        points.push(Vec2::new(a.sin() * radius, a.cos() * radius - base));
    }
    lathe(&points, segments)
}

pub fn capsule(radius: f32, height: f32, segments: u32, rings: u32) -> Mesh {
    let radius = radius.min(height * 0.5);
    let mut points = Vec::new();
    for i in 0..=rings {
        let a = FRAC_PI_2 * i as f32 / rings as f32;
        points.push(Vec2::new(a.sin() * radius, radius - a.cos() * radius));
    }
    for i in 0..=rings {
        let a = FRAC_PI_2 * i as f32 / rings as f32;
        points.push(Vec2::new(a.cos() * radius, height - radius + a.sin() * radius));
    }
    points.dedup_by(|a, b| a.distance(*b) < 1e-5);
    lathe(&points, segments)
}

pub fn torus(radius: f32, tube: f32, segments: u32, sides: u32, arc: f32) -> Mesh {
    let closed = arc >= 359.9;
    let rows = if closed { segments } else { segments + 1 };
    let mut mesh = Mesh::default();
    for i in 0..rows {
        let turn = Quat::from_rotation_y(arc.to_radians() * i as f32 / segments as f32);
        for j in 0..sides {
            let b = (j as f32 + 0.5) / sides as f32 * TAU;
            mesh.push_vertex(turn * Vec3::new(radius + b.cos() * tube, tube + b.sin() * tube, 0.0));
        }
    }
    for i in 0..segments {
        let (a, b) = (i * sides, (i + 1) % rows * sides);
        for j in 0..sides {
            let k = (j + 1) % sides;
            mesh.push_face([a + j, a + k, b + k, b + j], SIDE);
        }
    }
    if !closed {
        mesh.push_face((0..sides).rev().collect::<Vec<_>>(), SIDE);
        mesh.push_face((segments * sides..rows * sides).collect::<Vec<_>>(), SIDE);
    }
    if mesh.volume() < 0.0 {
        mesh.flip();
    }
    mesh
}

pub fn icosphere(radius: f32, detail: u32) -> Mesh {
    let mut mesh = unit_icosphere(detail);
    mesh.positions.iter_mut().for_each(|p| *p *= radius);
    let low = mesh.bounds().min.y;
    mesh.translate(Vec3::Y * -low);
    mesh
}

pub(crate) fn unit_icosphere(detail: u32) -> Mesh {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let corners = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let triangles: [[u32; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let mut mesh = Mesh::default();
    mesh.positions.extend(corners.map(|c| Vec3::from(c).normalize()));
    triangles.iter().for_each(|t| mesh.push_face(*t, 0));
    for _ in 0..detail {
        let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next = Mesh { positions: mesh.positions.clone(), faces: Vec::new() };
        for face in &mesh.faces {
            let [a, b, c] = [face.verts[0], face.verts[1], face.verts[2]];
            let mut mid = |a: u32, b: u32| {
                *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let p = (mesh.positions[a as usize] + mesh.positions[b as usize]).normalize();
                    next.positions.push(p);
                    (next.positions.len() - 1) as u32
                })
            };
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            for tri in [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]] {
                next.push_face(tri, 0);
            }
        }
        mesh = next;
    }
    mesh
}
