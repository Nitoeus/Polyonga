//! Simple versions of a mesh for games: hulls and several steps with fewer triangles.

use glam::{Vec2, Vec3, vec3};
use polyonga_geometry::decimate::{decimate, reduce};
use polyonga_geometry::follow::follow_merged;
use polyonga_geometry::hull::hull;
use polyonga_geometry::topology::unique_edges;
use polyonga_geometry::{Mesh, Shape, Uvs};

fn all_shapes() -> Vec<Mesh> {
    Shape::all().iter().map(Shape::build).collect()
}

/// Closed, without dents, and around all points but for `allowed`.
fn check(out: &Mesh, points: &[Vec3], allowed: f32) {
    out.validate().unwrap();
    let edges: std::collections::HashSet<_> = out.faces.iter().flat_map(|f| f.edges()).collect();
    assert_eq!(edges.len(), out.faces.len() * 3);
    assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))), "the hull has a hole");
    assert!(out.volume() > 0.0);
    for face in 0..out.faces.len() {
        let (normal, at) = (out.face_normal(face), out.face_center(face));
        let highest = points.iter().map(|p| (*p - at).dot(normal)).fold(0.0, f32::max);
        assert!(highest <= allowed, "a point is {highest} outside");
    }
}

#[test]
fn hulls_hold_every_shape() {
    for mesh in all_shapes() {
        let size = mesh.bounds().size().max_element();
        let Some(out) = hull(&mesh.positions, usize::MAX) else {
            assert!(mesh.bounds().size().min_element() < size * 1e-2);
            continue;
        };
        check(&out, &mesh.positions, size * 1e-3);
        assert!(out.volume() >= mesh.volume() * 0.999);
    }
}

#[test]
fn hulls_have_no_needless_corners() {
    // A block of points: only its eight corners count.
    let steps = || (0..6).map(|i| i as f32 / 5.0);
    let grid: Vec<Vec3> =
        steps().flat_map(|x| steps().flat_map(move |y| steps().map(move |z| vec3(x, y, z)))).collect();
    let out = hull(&grid, usize::MAX).unwrap();
    assert_eq!((out.positions.len(), out.faces.len()), (8, 12));
    check(&out, &grid, 1e-5);
    assert!((out.volume() - 1.0).abs() < 1e-5);
}

#[test]
fn hulls_keep_to_the_limit() {
    let turn = |i: usize| i as f32 * 2.399_963;
    let ball: Vec<Vec3> = (0..5000)
        .map(|i| {
            let y = 1.0 - (i as f32 + 0.5) / 2500.0;
            let r = (1.0 - y * y).sqrt();
            vec3(turn(i).cos() * r, y, turn(i).sin() * r)
        })
        .collect();
    let out = hull(&ball, 64).unwrap();
    assert_eq!(out.positions.len(), 64);
    check(&out, &ball, 0.1);
    check(&hull(&ball, usize::MAX).unwrap(), &ball, 1e-3);
}

#[test]
fn flat_points_have_no_hull() {
    assert!(hull(&[], 64).is_none());
    assert!(hull(&[Vec3::ONE; 9], 64).is_none());
    assert!(hull(&[Vec3::ZERO, Vec3::X, Vec3::X * 2.0, Vec3::X * 3.0], 64).is_none());
    assert!(hull(&[Vec3::ZERO, Vec3::X, Vec3::Z, vec3(1.0, 0.0, 1.0), vec3(0.5, 1e-5, 0.2)], 64).is_none());
}

fn ball() -> Mesh {
    let mut mesh = Shape::all().into_iter().find(|s| s.kind() == "sphere").unwrap().build();
    mesh = polyonga_geometry::Modifier::Subdivide { levels: 2, smooth: true, crease: 0.0 }.apply(mesh);
    mesh
}

#[test]
fn steps_are_like_single_ones() {
    let mesh = ball();
    let kinds: Vec<u32> = mesh.faces.iter().map(|f| u32::from(f.slot)).collect();
    let steps = reduce(&mesh, &kinds, |_| false, &[1.0, 0.5, 0.25]);
    assert_eq!(steps.len(), 3);
    for (step, ratio) in steps.iter().zip([1.0, 0.5, 0.25]) {
        let alone = decimate(&mesh, ratio, true);
        assert_eq!(step.kinds.len(), step.mesh.faces.len());
        assert_eq!(step.mesh.triangle_count(), alone.triangle_count());
        let (a, b) = (step.mesh.volume(), alone.volume());
        assert!((a - b).abs() < a * 1e-3);
    }
}

#[test]
fn points_know_what_they_became() {
    // Two balls in one place, which must not take the movements of each other.
    let mut mesh = ball();
    let count = mesh.positions.len();
    mesh.append(&ball());
    let kinds = vec![0; mesh.faces.len()];
    let way = |v: usize| if v < count { mesh.positions[v] } else { mesh.positions[v] * -2.0 };
    let moves: Vec<Vec3> = (0..count * 2).map(way).collect();
    for step in reduce(&mesh, &kinds, |_| false, &[1.0, 0.5, 0.1]) {
        assert_eq!(step.into.len(), count * 2);
        let found = &follow_merged(&mesh, &[&moves], &step.mesh, &step.into)[0];
        let mut is_known = vec![false; step.mesh.positions.len()];
        for (v, &new) in step.into.iter().enumerate() {
            let new = new as usize;
            is_known[new] = true;
            let wanted = step.mesh.positions[new] * if v < count { 1.0 } else { -2.0 };
            assert!(found[new].distance(wanted) < 0.1, "{v}: {} instead of {wanted}", found[new]);
        }
        assert!(is_known.into_iter().all(|k| k));
    }
}

#[test]
fn layouts_follow_to_fewer_faces() {
    // A cylinder is one piece that starts and ends at the same edge.
    let kind = |name: &str| Shape::all().into_iter().find(|s| s.kind() == name).unwrap().build();
    for mesh in [kind("cylinder"), ball()] {
        let mesh = polyonga_geometry::Modifier::Subdivide { levels: 2, smooth: false, crease: 0.0 }.apply(mesh);
        let uvs = Uvs::unwrap(&mesh, Vec3::ONE, 66.0, Vec2::splat(1024.0), 4.0);
        let cuts = uvs.cuts(&mesh);
        assert!(!cuts.is_empty() && cuts.len() < unique_edges(&mesh).len() / 2);
        let step = reduce(&mesh, &uvs.piece_of, |e| cuts.contains(&e), &[0.3]).remove(0);
        assert!(step.mesh.triangle_count() < mesh.triangle_count() / 2);
        let less = uvs.carry(&mesh, &step.mesh, step.kinds);

        // The picture has the same size everywhere, so nothing runs across it.
        let scale = |mesh: &Mesh, uvs: &Uvs, face: usize| {
            let verts = &mesh.faces[face].verts;
            let flat: Vec<Vec2> = verts.iter().map(|&v| uvs.at(mesh, face, v)).collect();
            let sides = (0..verts.len()).map(|i| {
                let j = (i + 1) % verts.len();
                let length = mesh.positions[verts[i] as usize].distance(mesh.positions[verts[j] as usize]);
                flat[i].distance(flat[j]) / length
            });
            sides.fold(0.0, f32::max)
        };
        let most = (0..mesh.faces.len()).map(|f| scale(&mesh, &uvs, f)).fold(0.0, f32::max);
        for face in 0..step.mesh.faces.len() {
            let found = scale(&step.mesh, &less, face);
            assert!(found < most * 1.5, "face {face}: {found} instead of {most}");
        }
    }
}
