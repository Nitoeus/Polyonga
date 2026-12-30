//! The mesh check finds planted defects, accepts good models and repairs simple cases.

use glam::Vec3;
use polyonga_geometry::check::{check, repair};
use polyonga_geometry::csg::boolean;
use polyonga_geometry::shape::*;
use polyonga_geometry::*;

fn cube() -> Mesh {
    Shape::Box(BoxShape::default()).build()
}

fn assert_repaired(name: &str, mesh: &Mesh, volume: f32) {
    assert!(!check(mesh).is_clean(), "{name} has a defect");
    let fixed = repair(mesh);
    fixed.validate().unwrap();
    let report = check(&fixed);
    assert!(report.is_clean(), "{name}: {report:?}");
    assert!((fixed.volume() - volume).abs() < 1e-3, "{name}: {}", fixed.volume());
}

#[test]
fn accepts_every_shape_and_modifier() {
    for shape in Shape::all() {
        let report = check(&shape.build());
        assert!(report.is_clean(), "{}: {report:?}", shape.kind());
        for modifier in Modifier::all() {
            // Random movement can really turn small faces over.
            if modifier.kind() != "jitter" {
                let report = check(&modifier.apply(shape.build()));
                assert!(report.is_clean(), "{} + {}: {report:?}", shape.kind(), modifier.kind());
            }
        }
    }
}

#[test]
fn accepts_hollow_bodies() {
    let mut inner = Shape::Box(BoxShape { size: Vec3::splat(0.5) }).build();
    inner.translate(Vec3::Y * 0.25);
    let hollow = boolean(&cube(), &inner, BooleanOp::Subtract).unwrap();
    assert!((hollow.volume() - 0.875).abs() < 1e-3);
    assert!(check(&hollow).is_clean());
    // The same box inside out, without anything around it.
    inner.flip();
    assert_eq!(check(&inner).flipped_faces.len(), 6);
}

#[test]
fn finds_and_closes_holes() {
    let mut mesh = cube();
    mesh.faces.remove(0);
    let report = check(&mesh);
    assert_eq!((report.holes, report.open_edges.len(), report.problems()), (1, 4, 1));
    assert_repaired("one hole", &mesh, 1.0);
    let opposite = (1..6).find(|&f| cube().face_normal(f).dot(cube().face_normal(0)) < -0.9).unwrap();
    mesh.faces.remove(opposite - 1);
    assert_eq!(check(&mesh).holes, 2);
    assert_repaired("two holes", &mesh, 1.0);
}

#[test]
fn finds_and_turns_flipped_faces() {
    let mut mesh = cube();
    mesh.faces[2].verts.reverse();
    assert_eq!(check(&mesh).flipped_faces, [2]);
    assert_repaired("one flipped face", &mesh, 1.0);
    mesh = cube();
    mesh.flip();
    assert_eq!(check(&mesh).flipped_faces.len(), 6);
    assert_repaired("inside out", &mesh, 1.0);
}

#[test]
fn finds_and_removes_flat_triangles() {
    let mut mesh = cube();
    // A triangle without area along one edge, as other programs leave them.
    let (a, b) = (mesh.faces[0].verts[0], mesh.faces[0].verts[1]);
    let middle = (mesh.positions[a as usize] + mesh.positions[b as usize]) * 0.5;
    let middle = mesh.push_vertex(middle);
    mesh.faces[0].verts.insert(1, middle);
    mesh.push_face([a, b, middle], 0);
    let report = check(&mesh);
    assert_eq!((report.degenerate_faces.as_slice(), report.holes), (&[6][..], 0));
    assert_repaired("flat triangle", &mesh, 1.0);
}

#[test]
fn joins_loose_faces() {
    let whole = cube();
    let mut loose = Mesh::default();
    for f in 0..whole.faces.len() {
        let faces = (0..whole.faces.len()).filter(|&i| i != f).collect();
        loose.append(&MeshOp::DeleteFaces { faces }.apply(&whole).unwrap().mesh);
    }
    assert_eq!(loose.positions.len(), 24);
    assert_repaired("loose faces", &loose, 1.0);
    assert_eq!(repair(&loose).positions.len(), 8);
}

#[test]
fn reports_edges_with_too_many_faces() {
    let mut mesh = cube();
    let mut other = cube();
    other.translate(Vec3::new(1.0, 1.0, 0.0));
    mesh.append(&other);
    mesh.weld(1e-5);
    let report = check(&mesh);
    assert_eq!((report.crowded_edges.len(), report.holes), (1, 0));
    assert!(report.flipped_faces.is_empty());
    assert_eq!(repair(&mesh).faces.len(), 12, "this needs a person to decide");
}

#[test]
fn counts_triangles() {
    assert_eq!(check(&cube()).triangles, 12);
}
