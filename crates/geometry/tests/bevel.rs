//! Rounded edges are even, closed and free of broken triangles.

use glam::{Vec2, Vec3};
use polyonga_geometry::check::check;
use polyonga_geometry::shape::*;
use polyonga_geometry::topology::EdgeMap;
use polyonga_geometry::*;
use std::f32::consts::TAU;

fn bevel(mesh: Mesh, width: f32, rounds: u32) -> Mesh {
    Modifier::Bevel { width, rounds, classic: false }.apply(mesh)
}

fn assert_good(name: &str, mesh: &Mesh) {
    mesh.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
    let report = check(mesh);
    assert!(report.is_clean(), "{name}: {report:?}");
    let edges = EdgeMap::new(mesh);
    let folds = mesh.faces.iter().enumerate().flat_map(|(f, face)| face.edges().map(move |e| (f, e)));
    let folds = folds
        .filter(|&(f, (a, b))| edges.twin(a, b).is_some_and(|g| mesh.face_normal(f).dot(mesh.face_normal(g)) < -0.5));
    assert_eq!(folds.count(), 0, "{name} folds over");
}

fn outlines() -> Vec<(&'static str, Vec<Vec2>)> {
    let circle = |f: &dyn Fn(f32) -> Vec2| (0..40).map(|i| f(i as f32 / 40.0 * TAU)).collect();
    let rounded = |a: f32| {
        // Ten points at each corner of a rectangle.
        let step = (a / TAU * 40.0).round();
        let (corner, i) = ((step / 10.0).floor(), step % 10.0);
        let side = |angle: f32| Vec2::from_angle(angle).signum();
        let middle = side((corner + 0.5) * TAU / 4.0) * Vec2::new(0.55, 0.63);
        middle + Vec2::from_angle((corner + i / 9.0) * TAU / 4.0) * 0.25
    };
    vec![
        ("ellipse", circle(&|a| Vec2::from_angle(a) * Vec2::new(0.8, 0.88))),
        ("wavy", circle(&|a| Vec2::from_angle(a) * (0.75 + 0.18 * (3.0 * a).sin()))),
        ("rounded rectangle", circle(&rounded)),
    ]
}

#[test]
fn strips_across_a_box_edge_are_equal() {
    let cube = Shape::Box(BoxShape { size: Vec3::new(1.6, 1.76, 1.52) }).build();
    for rounds in 1..=8 {
        let mesh = bevel(cube.clone(), 0.34, rounds);
        assert_good(&format!("box {rounds}"), &mesh);
        // Strips along z between the top and the right side.
        let strips: Vec<f32> = (0..mesh.faces.len())
            .filter(|&f| {
                let n = mesh.face_normal(f);
                n.z.abs() < 1e-3 && n.x > 1e-2 && n.y > 1e-2
            })
            .map(|f| {
                let points = mesh.faces[f].verts.iter().map(|&v| mesh.positions[v as usize].truncate());
                let points: Vec<Vec2> = points.collect();
                points.iter().map(|p| p.distance(points[0])).fold(0.0, f32::max)
            })
            .collect();
        assert_eq!(strips.len(), rounds as usize);
        let (least, most) = strips.iter().fold((f32::MAX, 0.0f32), |(a, b), &s| (a.min(s), b.max(s)));
        assert!(most / least < 1.01, "{rounds} rounds: {strips:?}");
        let expected = 2.0 * 0.34 * (TAU / 8.0 / rounds as f32).sin();
        assert!((most - expected).abs() < 1e-3, "{rounds} rounds: {most} instead of {expected}");
    }
}

#[test]
fn curved_outlines_stay_clean() {
    for (name, points) in outlines() {
        let base = Shape::Extrude(Extrude { points, depth: 1.52, taper: 1.0 }).build();
        for rounds in 1..=8 {
            let mesh = bevel(base.clone(), 0.28, rounds);
            assert_good(&format!("{name} {rounds}"), &mesh);
            assert!(mesh.volume() < base.volume() * 0.99, "{name} {rounds} is really beveled");
        }
    }
}

#[test]
fn every_shape_can_be_beveled_with_every_width() {
    for shape in Shape::all() {
        for width in [0.001, 0.05, 0.3, 50.0] {
            for rounds in [1, 2, 5] {
                let mesh = bevel(shape.build(), width, rounds);
                assert_good(&format!("{} {width} {rounds}", shape.kind()), &mesh);
            }
        }
    }
}

#[test]
fn wild_meshes_do_not_break_it() {
    let cube = Shape::Box(BoxShape::default()).build();
    for faces in [vec![0], vec![0, 1], vec![0, 2, 4]] {
        let open = MeshOp::DeleteFaces { faces }.apply(&cube).unwrap().mesh;
        let mesh = bevel(open, 0.1, 3);
        mesh.validate().unwrap();
        assert!(check(&mesh).flipped_faces.is_empty());
    }
    // Two boxes that share one edge.
    let mut pair = cube.clone();
    let mut other = cube.clone();
    other.translate(Vec3::new(1.0, 1.0, 0.0));
    pair.append(&other);
    pair.weld(1e-5);
    bevel(pair, 0.1, 3).validate().unwrap();
    assert_eq!(bevel(cube.clone(), 0.0, 3), cube);
    assert_eq!(bevel(cube.clone(), f32::NAN, 3), cube);
    assert_eq!(bevel(Mesh::default(), 0.1, 3), Mesh::default());
}
