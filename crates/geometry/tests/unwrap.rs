//! Laying surfaces flat for pictures.

use glam::{Vec2, Vec3};
use polyonga_geometry::triangulate::triangulate;
use polyonga_geometry::{Mesh, Modifier, Shape, Uvs};

const ANGLE: f32 = 66.0;
const PAGE: Vec2 = Vec2::splat(1024.0);
const GAP: f32 = 4.0;

/// Pixels that more than one triangle covers, counted without the code under test.
fn double_pixels(mesh: &Mesh, uvs: &Uvs, size: usize) -> usize {
    let mut owner = vec![usize::MAX; size * size];
    let mut double = 0;
    let mut number = 0;
    for (f, face) in mesh.faces.iter().enumerate() {
        for triangle in triangulate(mesh, &face.verts) {
            number += 1;
            let [a, b, c] = triangle.map(|v| uvs.at(mesh, f, v) * size as f32);
            let area = (b - a).perp_dot(c - a);
            let (min, max) = (a.min(b).min(c).floor(), a.max(b).max(c).ceil());
            for y in min.y as usize..max.y as usize {
                for x in min.x as usize..max.x as usize {
                    let p = Vec2::new(x as f32, y as f32) + 0.5;
                    // Pixels on an edge belong to both sides, so only the inside counts.
                    let inside = [(a, b), (b, c), (c, a)]
                        .iter()
                        .all(|&(p0, p1)| (p1 - p0).perp_dot(p - p0) * area.signum() > (p1 - p0).length() * 0.05);
                    if inside {
                        let known = std::mem::replace(&mut owner[y * size + x], number);
                        double += usize::from(known != usize::MAX);
                    }
                }
            }
        }
    }
    double
}

#[track_caller]
fn check(name: &str, mesh: &Mesh) -> Uvs {
    let uvs = Uvs::unwrap(mesh, Vec3::ONE, ANGLE, PAGE, GAP);
    assert_eq!(uvs.overlaps, 0, "{name}");
    assert_eq!(double_pixels(mesh, &uvs, 1024), 0, "{name} covers itself");
    for f in 0..mesh.faces.len() {
        for uv in uvs.of(f) {
            assert!(uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all(), "{name}: {uv} is outside");
        }
    }
    uvs
}

#[test]
fn no_shape_covers_itself() {
    for shape in Shape::all() {
        let mesh = shape.build();
        let uvs = check(shape.kind(), &mesh);
        println!("{:14} {:4} pieces, stretch {:.2}", shape.kind(), uvs.pieces, uvs.most_stretch());
        assert!(uvs.most_stretch() < 3.0, "{}: {}", shape.kind(), uvs.most_stretch());
    }
}

#[test]
fn no_modified_shape_covers_itself() {
    for modifier in Modifier::all() {
        for shape in Shape::all().into_iter().filter(|s| !matches!(s.kind(), "rock")) {
            let mesh = modifier.apply(shape.build());
            if mesh.faces.len() < 20_000 {
                check(&format!("{} {}", modifier.kind(), shape.kind()), &mesh);
            }
        }
    }
}

#[test]
fn simple_shapes_stay_exact() {
    let cube = check("box", &Shape::Box(Default::default()).build());
    assert_eq!(cube.pieces, 6);
    assert!(cube.most_stretch() < 1.001);
    // The side is rolled out in one piece, next to the two ends.
    let cylinder = check("cylinder", &Shape::Cylinder(Default::default()).build());
    assert_eq!(cylinder.pieces, 3);
    for (uvs, name) in [(&cube, "box"), (&cylinder, "cylinder")] {
        let widest = (0..uvs.stretch.len()).flat_map(|f| uvs.of(f)).map(|c| c.x).fold(0.0, f32::max);
        assert!(widest > 0.97, "{name} leaves room: {widest}");
    }
    assert!(cylinder.most_stretch() < 1.001);
}

#[test]
fn walls_stand_upright_and_are_not_mirrored() {
    let mesh = Shape::Box(Default::default()).build();
    let uvs = check("box", &mesh);
    for f in (0..mesh.faces.len()).filter(|&f| mesh.face_normal(f).y.abs() < 0.1) {
        let verts = &mesh.faces[f].verts;
        let at = |v: u32| (mesh.positions[v as usize], uvs.at(&mesh, f, v));
        let right = Vec3::Y.cross(mesh.face_normal(f));
        for pair in verts.windows(2) {
            let ((p, a), (q, b)) = (at(pair[0]), at(pair[1]));
            // Pictures begin at the top, so higher points have a smaller second number.
            assert!(((q.y - p.y) * (a.y - b.y)) > -1e-6);
            assert!(((q - p).dot(right) * (b.x - a.x)) > -1e-6);
        }
    }
}

#[test]
fn real_lengths_count() {
    let mesh = Shape::Box(Default::default()).build();
    let uvs = Uvs::unwrap(&mesh, Vec3::new(3.0, 1.0, 1.0), ANGLE, PAGE, GAP);
    let front = (0..6).find(|&f| mesh.face_normal(f).z > 0.9).unwrap();
    let (min, max) = uvs.of(front).iter().fold((Vec2::ONE, Vec2::ZERO), |(a, b), &c| (a.min(c), b.max(c)));
    let size = max - min;
    assert!((size.x / size.y - 3.0).abs() < 0.01, "{size}");

    // On a picture that is twice as wide, everything takes half of its width.
    let uvs = Uvs::unwrap(&mesh, Vec3::ONE, ANGLE, Vec2::new(2048.0, 1024.0), GAP);
    let (min, max) = uvs.of(front).iter().fold((Vec2::ONE, Vec2::ZERO), |(a, b), &c| (a.min(c), b.max(c)));
    assert!(((max - min).y / (max - min).x - 2.0).abs() < 0.01);
}

#[test]
fn broken_and_empty_meshes_do_no_harm() {
    assert_eq!(Uvs::unwrap(&Mesh::default(), Vec3::ONE, ANGLE, PAGE, GAP).pieces, 0);
    let mut mesh = Mesh { positions: vec![Vec3::ZERO, Vec3::X, Vec3::X, Vec3::Y], ..Mesh::default() };
    mesh.push_face([0, 1, 2], 0);
    mesh.push_face([0, 1, 3], 0);
    mesh.push_face([1, 0, 3], 0);
    mesh.push_face([0, 1, 3], 0);
    let uvs = Uvs::unwrap(&mesh, Vec3::ONE, ANGLE, PAGE, 200.0);
    assert!((0..4).all(|f| uvs.of(f).iter().all(|c| c.is_finite())));
}

/// Prints how long large meshes take: `cargo test -p polyonga-geometry --test unwrap -- --ignored --nocapture`
#[test]
#[ignore = "only measures"]
fn speed() {
    let mut mesh = Shape::all().into_iter().find(|s| s.kind() == "sphere").unwrap().build();
    for levels in 1..=5 {
        mesh = Modifier::all().into_iter().find(|m| m.kind() == "subdivide").unwrap().apply(mesh);
        let start = std::time::Instant::now();
        let uvs = Uvs::unwrap(&mesh, Vec3::ONE, ANGLE, PAGE, GAP);
        println!(
            "{levels}: {} triangles, {} pieces, stretch {:.2}, {:?}",
            mesh.triangle_count(),
            uvs.pieces,
            uvs.most_stretch(),
            start.elapsed()
        );
    }
}
