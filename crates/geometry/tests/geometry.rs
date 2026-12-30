use glam::{Vec2, Vec3};
use polyonga_geometry::csg::boolean;
use polyonga_geometry::shape::*;
use polyonga_geometry::topology::open_edge_count;
use polyonga_geometry::triangulate::{signed_area, triangulate_2d};
use polyonga_geometry::*;

fn assert_solid(name: &str, mesh: &Mesh) {
    mesh.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(open_edge_count(mesh), 0, "{name} is not watertight");
    assert!(mesh.volume() > 0.0, "{name} is inside out: {}", mesh.volume());
}

fn cube() -> Mesh {
    Shape::Box(BoxShape::default()).build()
}

#[test]
fn every_shape_is_solid_and_rests_on_the_ground() {
    for shape in Shape::all() {
        let mesh = shape.build();
        assert_solid(shape.kind(), &mesh);
        let low = mesh.bounds().min.y;
        assert!(low.abs() < 0.02, "{} starts at {low}", shape.kind());
    }
}

#[test]
fn extreme_parameters_stay_solid() {
    let shapes = [
        Shape::Roof(Roof { ridge: 0.0, ..Default::default() }),
        Shape::Roof(Roof { ridge: 0.5, ..Default::default() }),
        Shape::Sphere(Sphere { coverage: 0.5, ..Default::default() }),
        Shape::Torus(Torus { arc: 180.0, ..Default::default() }),
        Shape::Gear(Gear { hole: 0.0, ..Default::default() }),
        Shape::Capsule(Capsule { radius: 5.0, ..Default::default() }),
        Shape::Arch(Arch { size: Vec3::new(2.0, 1.0, 0.3), ..Default::default() }),
        Shape::Cylinder(Cylinder { sides: 0, radius: -1.0, ..Default::default() }),
    ];
    for shape in shapes {
        assert_solid(shape.kind(), &shape.build());
    }
}

#[test]
fn every_modifier_keeps_every_shape_closed() {
    for shape in Shape::all() {
        for modifier in Modifier::all() {
            let mesh = modifier.apply(shape.build());
            mesh.validate().unwrap();
            assert_eq!(open_edge_count(&mesh), 0, "{} + {}", shape.kind(), modifier.kind());
        }
    }
}

#[test]
fn bevel_cuts_a_cube_into_26_faces() {
    let mesh = Modifier::Bevel { width: 0.1, rounds: 1, classic: false }.apply(cube());
    assert_eq!(mesh.faces.len(), 6 + 12 + 8);
    assert_eq!(mesh.positions.len(), 24);
    assert_solid("bevel", &mesh);
    assert!((mesh.bounds().size() - Vec3::ONE).length() < 1e-5);
}

#[test]
fn oversized_bevel_is_limited() {
    for (rounds, classic) in [(1, true), (2, true), (3, true), (1, false), (3, false), (8, false)] {
        let mesh = Modifier::Bevel { width: 50.0, rounds, classic }.apply(cube());
        assert_solid("huge bevel", &mesh);
        assert!(mesh.bounds().size().max_element() < 1.001);
    }
}

#[test]
fn booleans_have_the_right_volume() {
    let a = cube();
    let mut b = cube();
    b.translate(Vec3::new(0.5, 0.25, 0.25));
    let overlap = 0.5 * 0.75 * 0.75;
    for (op, expected) in
        [(BooleanOp::Union, 2.0 - overlap), (BooleanOp::Subtract, 1.0 - overlap), (BooleanOp::Intersect, overlap)]
    {
        let mesh = boolean(&a, &b, op).unwrap();
        assert_solid(op.kind(), &mesh);
        assert!((mesh.volume() - expected).abs() < 1e-3, "{op:?}: {}", mesh.volume());
    }
}

#[test]
fn boolean_results_can_be_beveled() {
    let mut cutter = Shape::Cylinder(Cylinder { radius: 0.25, top_radius: 0.25, height: 2.0, sides: 10 }).build();
    cutter.translate(Vec3::Y * -0.5);
    let drilled = boolean(&cube(), &cutter, BooleanOp::Subtract).unwrap();
    assert_solid("drilled", &drilled);
    let beveled = Modifier::Bevel { width: 0.03, rounds: 1, classic: false }.apply(drilled);
    assert_eq!(open_edge_count(&beveled), 0);
    assert!(beveled.volume() > 0.5);
}

#[test]
fn curved_booleans_are_closed() {
    let a = Shape::Sphere(Sphere { segments: 16, rings: 10, ..Default::default() }).build();
    let mut b = Shape::Icosphere(Icosphere { detail: 2, ..Default::default() }).build();
    b.translate(Vec3::new(0.31, 0.17, 0.05));
    // Many offsets, because rounding problems only show up in some of them.
    for i in 0..12 {
        b.translate(Vec3::new(-0.037, 0.023, 0.011 * i as f32));
        for op in BooleanOp::ALL {
            assert_solid(&format!("{} {i}", op.kind()), &boolean(&a, &b, op).unwrap());
        }
    }
}

#[test]
fn mesh_edits_keep_the_cube_closed() {
    let ops = [
        MeshOp::ExtrudeFaces { faces: vec![1, 2], distance: 0.4 },
        MeshOp::InsetFaces { faces: vec![1], amount: 0.3, together: false },
        MeshOp::SubdivideFaces { faces: vec![0, 3] },
        MeshOp::LoopCut { edge: (0, 4), position: 0.25 },
        MeshOp::MergeVerts { verts: vec![0, 1] },
        MeshOp::PaintFaces { faces: vec![0], swatch: 3 },
        MeshOp::TransformVerts {
            verts: vec![4, 5, 6, 7],
            scale: Vec3::splat(0.5),
            rotation: Vec3::Y * 20.0,
            radius: 0.0,
        },
    ];
    for op in ops {
        let result = op.apply(&cube()).unwrap();
        assert_solid(&format!("{op:?}"), &result.mesh);
    }
    let cut = MeshOp::LoopCut { edge: (0, 4), position: 0.25 }.apply(&cube()).unwrap().mesh;
    assert_eq!(cut.faces.len(), 10);
    assert_eq!(cut.positions.iter().filter(|p| (p.y - 0.25).abs() < 1e-5).count(), 4);
}

#[test]
fn bad_indices_are_reported() {
    assert!(MeshOp::DeleteFaces { faces: vec![99] }.apply(&cube()).is_err());
    assert!(MeshOp::MoveVerts { verts: vec![99], offset: Vec3::X, radius: 0.0 }.apply(&cube()).is_err());
    assert!(MeshOp::LoopCut { edge: (0, 6), position: 0.5 }.apply(&cube()).is_err());
}

#[test]
fn concave_polygons_triangulate_to_the_same_area() {
    let star: Vec<Vec2> = (0..10)
        .map(|i| {
            let a = i as f32 / 10.0 * std::f32::consts::TAU;
            Vec2::from_angle(a) * if i % 2 == 0 { 1.0 } else { 0.4 }
        })
        .collect();
    let triangles = triangulate_2d(&star);
    assert_eq!(triangles.len(), 8);
    let area: f32 = triangles.iter().map(|t| signed_area(&t.map(|i| star[i]))).sum();
    assert!((area - signed_area(&star)).abs() < 1e-5);
}
