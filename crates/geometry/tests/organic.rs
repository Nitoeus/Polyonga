//! Rounding, blending, even surfaces and fewer triangles.

use glam::{Mat4, Vec3, vec3};
use polyonga_geometry::check::check;
use polyonga_geometry::decimate::decimate;
use polyonga_geometry::remesh::{area, blend, estimate, remesh, suitable_detail};
use polyonga_geometry::smooth::smooth_subdivide;
use polyonga_geometry::topology::open_edge_count;
use polyonga_geometry::{Axis, BooleanOp, Mesh, Modifier, Plane, Shape};

/// Every shape that encloses a volume.
fn solids() -> Vec<(&'static str, Mesh)> {
    let all = Shape::all().into_iter().map(|s| (s.kind(), s.build()));
    all.filter(|(_, m)| !m.faces.is_empty() && open_edge_count(m) == 0).collect()
}

fn ball(at: Vec3) -> Mesh {
    let mut ball = smooth_subdivide(&Shape::Sphere(Default::default()).build(), 1, 0.0);
    let center = ball.bounds().center();
    ball.translate(at - center);
    ball
}

fn assert_clean(mesh: &Mesh, what: &str) {
    let report = check(mesh);
    assert!(report.is_clean(), "{what}: {report:?}");
}

#[test]
fn rounding_keeps_every_shape_closed() {
    for (name, mesh) in solids() {
        for (levels, crease) in [(1, 0.0), (2, 0.0), (2, 40.0)] {
            let out = smooth_subdivide(&mesh, levels, crease);
            assert_eq!(open_edge_count(&out), 0, "{name}");
            assert!(out.volume() > 0.0, "{name}");
        }
    }
}

#[test]
fn rounding_turns_a_box_into_a_ball_unless_edges_are_sharp() {
    let cube = Shape::Box(Default::default()).build();
    let (center, half) = (cube.bounds().center(), cube.bounds().size().x * 0.5);
    let round = smooth_subdivide(&cube, 4, 0.0);
    assert_clean(&round, "round box");
    let reach: Vec<f32> = round.positions.iter().map(|p| p.distance(center)).collect();
    let (low, high) = (reach.iter().copied().fold(f32::MAX, f32::min), reach.iter().copied().fold(0.0, f32::max));
    assert!(high / low < 1.15 && high < half, "{low} {high}");

    let sharp = smooth_subdivide(&cube, 3, 30.0);
    assert!((sharp.volume() - cube.volume()).abs() < 1e-4, "creases keep the box");
    let mut marked = cube.clone();
    marked.sharp = cube.faces[0].edges().map(|(a, b)| (a.min(b), a.max(b))).collect();
    let out = smooth_subdivide(&marked, 2, 0.0);
    assert_eq!(out.sharp.len(), 16, "marks are handed on");
    assert_eq!(out.validate(), Ok(()));
}

#[test]
fn the_old_subdivision_is_unchanged() {
    let old = Modifier::Subdivide { levels: 2, smooth: false, crease: 0.0 };
    let cube = Shape::Box(Default::default()).build();
    assert!((old.apply(cube.clone()).volume() - cube.volume()).abs() < 1e-5);
}

#[test]
fn even_surfaces_are_closed_and_even() {
    for (name, mesh) in solids() {
        let detail = suitable_detail(mesh.bounds());
        let out = remesh(&mesh, detail).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_clean(&out, name);
        let (before, after) = (mesh.volume(), out.volume());
        assert!((after / before - 1.0).abs() < 0.12, "{name}: {before} {after}");
        assert!(out.faces.iter().all(|f| f.verts.len() == 4));
        let guess = estimate(area(&mesh, Vec3::ONE), detail) as f32 / out.triangle_count() as f32;
        assert!((0.5..1.6).contains(&guess), "{name}: {guess}");
    }
    let mut open = Shape::Box(Default::default()).build();
    open.faces.pop();
    assert!(remesh(&open, 0.05).is_err());
    assert!(remesh(&ball(Vec3::ZERO), 0.0).is_err());
    assert!(remesh(&ball(Vec3::ZERO), 1e-4).unwrap_err().contains("too fine"));
}

#[test]
fn an_even_surface_stays_symmetric() {
    for (name, mesh) in [("ball", ball(vec3(0.3, 0.0, 0.0))), ("box", Shape::Box(Default::default()).build())] {
        let out = remesh(&mesh, 0.037).unwrap();
        for axis in Axis::ALL {
            let twins = Plane::middle(&out, axis).twins(&out);
            let alone = twins.iter().filter(|t| t.is_none()).count();
            assert_eq!(alone, 0, "{name} {axis:?} of {}", twins.len());
        }
    }
}

#[test]
fn blending_makes_one_closed_shape() {
    let (mut a, mut b) = (ball(Vec3::ZERO), ball(vec3(0.55, 0.2, 0.0)));
    a.faces.iter_mut().for_each(|f| f.slot = 3);
    b.faces.iter_mut().for_each(|f| f.slot = 7);
    let volume = |op, radius| {
        let out = blend(&a, &b, op, radius, 0.03).unwrap();
        assert_clean(&out, op.kind());
        assert!(out.faces.iter().all(|f| f.slot == 3 || f.slot == 7));
        out.volume()
    };
    use polyonga_geometry::csg::boolean;
    for op in BooleanOp::ALL {
        let hard = boolean(&a, &b, op).unwrap().volume();
        assert!((volume(op, 0.0) / hard - 1.0).abs() < 0.03, "{op:?}");
    }
    let (little, much) = (volume(BooleanOp::Union, 0.05), volume(BooleanOp::Union, 0.3));
    assert!(much > little, "a longer transition fills more: {little} {much}");
    assert!(volume(BooleanOp::Subtract, 0.2) < volume(BooleanOp::Subtract, 0.0));
    let out = blend(&a, &b, BooleanOp::Union, 0.1, 0.03).unwrap();
    let left = out.faces.iter().filter(|f| f.slot == 3).count();
    assert!(left > 0 && left < out.faces.len(), "both colors are left");
}

#[test]
fn decimating_reaches_its_target() {
    let fine = |mesh: &Mesh| smooth_subdivide(mesh, 3, 40.0);
    for (name, mesh) in solids() {
        let mesh = fine(&mesh);
        if check(&mesh).crowded_edges.len() + check(&mesh).degenerate_faces.len() > 0 {
            continue;
        }
        let total = mesh.triangle_count();
        for ratio in [0.5, 0.25] {
            let out = decimate(&mesh, ratio, true);
            let target = total as f32 * ratio;
            let off = (out.triangle_count() as f32 - target).abs() / target;
            assert!(off < 0.02, "{name}: {} instead of {target}", out.triangle_count());
            assert_clean(&out, name);
            assert!(
                (out.volume() / mesh.volume() - 1.0).abs() < 0.03,
                "{name} {ratio}: {} {}",
                out.volume(),
                mesh.volume()
            );
        }
    }
}

#[test]
fn decimating_keeps_flat_shapes_and_color_borders() {
    let cube = Shape::Box(Default::default()).build();
    let fine = Modifier::Subdivide { levels: 4, smooth: false, crease: 0.0 }.apply(cube.clone());
    let out = decimate(&fine, 0.01, true);
    assert!((out.volume() - cube.volume()).abs() < 1e-3, "{}", out.volume());
    assert_eq!(decimate(&fine, 1.0, true), fine);

    let mut painted = ball(Vec3::ZERO);
    for f in 0..painted.faces.len() {
        painted.faces[f].slot = u16::from(painted.face_center(f).y > 0.0);
    }
    let area =
        |m: &Mesh| -> f32 { m.faces.iter().filter(|f| f.slot == 1).map(|f| m.area_vector(&f.verts).length()).sum() };
    let out = decimate(&painted, 0.3, true);
    assert!((area(&out) / area(&painted) - 1.0).abs() < 0.06, "{} {}", area(&out), area(&painted));

    let mut open = fine;
    open.faces.retain(|f| f.slot != 0 || f.verts[0] % 7 != 0);
    let out = decimate(&open, 0.4, true);
    assert_eq!(out.validate(), Ok(()));
    let mut moved = out.clone();
    moved.transform(Mat4::from_translation(Vec3::X));
    assert_eq!(moved.triangle_count(), out.triangle_count());
}
