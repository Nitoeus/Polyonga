//! Shaping with brushes.

use glam::{Vec3, vec3};
use polyonga_geometry::check::check;
use polyonga_geometry::remesh::remesh;
use polyonga_geometry::sculpt::Settings;
use polyonga_geometry::{Axis, Brush, Mesh, Normals, Plane, Sculptor, Shape};

fn ball() -> Mesh {
    let mut ball = remesh(&Shape::Sphere(Default::default()).build(), 0.04).unwrap();
    let center = ball.bounds().center();
    ball.translate(-center);
    ball
}

fn settings(brush: Brush) -> Settings {
    Settings { brush, radius: 0.2, strength: 0.5, invert: false, plane: None }
}

/// Goes over the right side of the ball from the back to the front.
fn stroke(sculptor: &mut Sculptor, settings: &Settings) {
    let at = |z: f32| vec3(0.45, 0.1, z);
    let mut last = sculptor.closest(at(-0.15)).unwrap();
    sculptor.touch(settings, last.0, last.1);
    for i in 1..=6 {
        let next = sculptor.closest(at(-0.15 + i as f32 * 0.05)).unwrap();
        last = sculptor.stroke(settings, last, next);
    }
}

#[test]
fn every_brush_keeps_the_mesh_closed_and_the_rest_untouched() {
    let start = ball();
    for brush in Brush::ALL {
        for invert in [false, true] {
            let mut sculptor = Sculptor::new(start.clone(), Vec3::ONE, 0.0);
            let settings = Settings { invert, ..settings(brush) };
            if brush == Brush::Grab {
                sculptor.grab(&settings, vec3(0.5, 0.0, 0.0));
                sculptor.drag(&settings, vec3(0.1, 0.0, 0.0));
                sculptor.drag(&settings, vec3(0.2, 0.05, 0.0));
            } else {
                stroke(&mut sculptor, &settings);
            }
            let out = sculptor.mesh();
            assert_ne!(out, &start, "{brush:?} does something");
            let report = check(out);
            assert!(report.open_edges.is_empty() && report.crowded_edges.is_empty(), "{brush:?}: {report:?}");
            assert_eq!(out.faces, start.faces);
            let far = start.positions.iter().zip(&out.positions).filter(|(p, _)| p.x < 0.0);
            assert!(far.into_iter().all(|(p, q)| p == q), "{brush:?} stays near");
            let (before, after) = (start.volume(), out.volume());
            match (brush, invert) {
                (Brush::Inflate, false) | (Brush::Grab, _) => assert!(after > before),
                (Brush::Inflate, true) | (Brush::Flatten | Brush::Smooth, false) => assert!(after < before),
                _ => {}
            }
        }
    }
}

#[test]
fn both_sides_stay_equal() {
    let start = ball();
    for brush in Brush::ALL {
        let mut sculptor = Sculptor::new(start.clone(), Vec3::ONE, 0.0);
        let plane = Plane { axis: Axis::X, at: 0.0 };
        assert!(plane.twins(&start).iter().all(Option::is_some));
        let settings = Settings { plane: Some(plane), ..settings(brush) };
        // Also right at the seam.
        for place in [vec3(0.5, 0.0, 0.0), vec3(0.08, 0.5, 0.0), vec3(0.0, 0.0, 0.5)] {
            if brush == Brush::Grab {
                sculptor.grab(&settings, place);
                sculptor.drag(&settings, vec3(0.05, 0.1, 0.05));
            } else {
                let (place, normal) = sculptor.closest(place).unwrap();
                sculptor.touch(&settings, place, normal);
            }
        }
        let alone = plane.twins(sculptor.mesh()).iter().filter(|t| t.is_none()).count();
        assert_eq!(alone, 0, "{brush:?}");
    }
}

#[test]
fn normals_follow_the_surface() {
    let mut sculptor = Sculptor::new(ball(), Vec3::ONE, 50.0);
    stroke(&mut sculptor, &settings(Brush::Inflate));
    let faces = sculptor.take_changes();
    assert!(!faces.is_empty() && faces.len() < sculptor.mesh().faces.len() / 2);
    assert!(sculptor.take_changes().is_empty());
    let expected = Normals::smooth(sculptor.mesh(), 50.0);
    let known = sculptor.normals().unwrap();
    for (f, face) in sculptor.mesh().faces.iter().enumerate() {
        for &v in &face.verts {
            let (a, b) = (expected.at(sculptor.mesh(), f, v), known.at(sculptor.mesh(), f, v));
            assert!(a.distance(b) < 1e-4, "face {f}: {a} {b}");
        }
    }
}

#[test]
fn a_ray_finds_the_changed_surface() {
    let mut sculptor = Sculptor::new(ball(), Vec3::ONE, 0.0);
    let ray = (vec3(5.0, 0.0, 0.0), Vec3::NEG_X);
    let before = sculptor.hit(ray.0, ray.1).unwrap().0.x;
    let grab = settings(Brush::Grab);
    sculptor.grab(&grab, vec3(before, 0.0, 0.0));
    sculptor.drag(&grab, vec3(0.3, 0.0, 0.0));
    let after = sculptor.hit(ray.0, ray.1).unwrap().0.x;
    assert!((after - before - 0.3).abs() < 0.03, "{before} {after}");
}

#[test]
fn the_brush_is_round_on_a_stretched_object() {
    // Three times as wide: a brush of 0.2 m reaches 0.067 units along x.
    let mut sculptor = Sculptor::new(ball(), vec3(3.0, 1.0, 1.0), 0.0);
    let before = sculptor.mesh().clone();
    let (place, normal) = sculptor.closest(vec3(0.0, 0.5, 0.0)).unwrap();
    sculptor.touch(&settings(Brush::Inflate), place, normal);
    let moved = before.positions.iter().zip(&sculptor.mesh().positions).filter(|(p, q)| p != q).map(|(p, _)| *p);
    let size = polyonga_geometry::Bounds::from_points(moved).size();
    assert!(size.x < 0.15 && size.z > 0.3, "{size}");
}

/// Run with optimizations: `cargo test --release -p polyonga-geometry --test sculpt -- --ignored --nocapture`.
#[test]
#[ignore = "measures time"]
fn brushes_are_quick_on_a_large_mesh() {
    let mesh = remesh(&Shape::Sphere(Default::default()).build(), 0.0056).unwrap();
    let count = mesh.triangle_count();
    for smooth in [0.0, 50.0] {
        let mut sculptor = Sculptor::new(mesh.clone(), Vec3::ONE, smooth);
        let settings = settings(Brush::Inflate);
        let (place, normal) = sculptor.closest(vec3(0.5, 0.5, 0.0)).unwrap();
        let mut times: Vec<f64> = (0..60)
            .map(|_| {
                let start = std::time::Instant::now();
                sculptor.hit(vec3(5.0, 0.5, 0.0), Vec3::NEG_X).unwrap();
                sculptor.touch(&settings, place, normal);
                sculptor.take_changes();
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{count} triangles, smooth {smooth}: median {:.1} ms, longest {:.1} ms", times[30], times[59]);
    }
}
