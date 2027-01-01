//! Movements that are passed on to a changed mesh.

use glam::{Vec3, vec3};
use polyonga_geometry::decimate::reduce;
use polyonga_geometry::follow::{follow, follow_merged};
use polyonga_geometry::rig::{Weights, carry_merged};
use polyonga_geometry::{Face, Mesh, MeshOp};

/// Two lips that touch each other at y = 0 with points of their own, and how far they open.
fn mouth() -> (Mesh, Vec<Vec3>) {
    let mut mesh = Mesh::default();
    let strip = |mesh: &mut Mesh, y: [f32; 2]| {
        let corners = [(0.0, y[0]), (1.0, y[0]), (1.0, y[1]), (0.0, y[1])];
        let verts: Vec<u32> = corners.iter().map(|&(x, y)| mesh.push_vertex(vec3(x, y, 0.0))).collect();
        mesh.faces.push(Face::new(verts, 0));
    };
    strip(&mut mesh, [0.0, 1.0]);
    strip(&mut mesh, [-1.0, 0.0]);
    let moves = (0..8).map(|v| if v == 6 || v == 7 { Vec3::NEG_Y } else { Vec3::ZERO }).collect();
    (mesh, moves)
}

/// Checks that the points at the height `y` belong to the lip that moves, or to the other one.
fn check(mesh: &Mesh, moves: &[Vec3]) {
    for face in &mesh.faces {
        let is_lower = face.verts.iter().any(|&v| mesh.positions[v as usize].y < 0.0);
        for &v in face.verts.iter().filter(|&&v| mesh.positions[v as usize].y == 0.0) {
            let wanted = if is_lower { Vec3::NEG_Y } else { Vec3::ZERO };
            assert_eq!(moves[v as usize], wanted, "{face:?}");
        }
    }
}

#[test]
fn closed_lips_keep_their_own_movements() {
    let (mesh, moves) = mouth();
    check(&mesh, &follow(&mesh, &[&moves], &mesh)[0]);

    // Points are numbered again when something is deleted or extruded.
    let without = MeshOp::DeleteFaces { faces: vec![0] }.apply(&mesh).unwrap().mesh;
    check(&without, &follow(&mesh, &[&moves], &without)[0]);
    let mut turned = mesh.clone();
    turned.faces.reverse();
    turned.drop_unused();
    assert_ne!(turned.positions, mesh.positions);
    check(&turned, &follow(&mesh, &[&moves], &turned)[0]);
}

#[test]
fn parts_that_touch_keep_their_own_bones_with_fewer_triangles() {
    const SIDES: u32 = 12;
    let mut mesh = Mesh::default();
    for side in [1.0, -1.0] {
        let base = mesh.positions.len() as u32;
        for i in 0..(SIDES + 1) * (SIDES + 1) {
            let (x, y) = ((i % (SIDES + 1)) as f32 / SIDES as f32, (i / (SIDES + 1)) as f32 / SIDES as f32);
            mesh.push_vertex(vec3(x, y * side, (x * 3.0).sin() * 0.3 - y * y * 0.4));
        }
        for i in (0..SIDES * SIDES).map(|i| base + i / SIDES * (SIDES + 1) + i % SIDES) {
            mesh.push_face([i, i + 1, i + SIDES + 2, i + SIDES + 1], 0);
        }
    }
    let count = mesh.positions.len();
    let bone = |v: usize| [(u16::from(v >= count / 2) + 1, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)];
    let weights = Weights((0..count).map(bone).collect());
    for step in reduce(&mesh, &vec![0; mesh.faces.len()], |_| false, &[0.5, 0.25]) {
        let found = carry_merged(&mesh, &weights, &step.mesh, &step.into);
        assert!(step.mesh.faces.len() < mesh.triangle_count() * 2 / 3);
        for face in &step.mesh.faces {
            let middle: f32 = face.verts.iter().map(|&v| step.mesh.positions[v as usize].y).sum();
            let wanted = if middle < 0.0 { 2 } else { 1 };
            assert!(face.verts.iter().all(|&v| found.share(v as usize, wanted) == 1.0), "{face:?}");
        }
    }
}

#[test]
fn triangles_without_area_move_nothing() {
    let mut mesh = Mesh::default();
    let corners = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0)];
    let [a, b, c, d] = corners.map(|(x, y)| mesh.push_vertex(vec3(x, y, 0.0)));
    for verts in [[a, b, c], [a, b, d], [b, c, d]] {
        mesh.push_face(verts, 0);
    }
    let moves = [Vec3::ZERO, Vec3::Z, Vec3::ZERO, Vec3::ZERO];
    assert_eq!(follow_merged(&mesh, &[&moves], &mesh, &[0, 1, 2, 3])[0], moves);
}
