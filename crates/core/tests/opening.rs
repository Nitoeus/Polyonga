//! Holes for doors and windows.

use glam::{Vec3, vec3};
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::shape::{BoxShape, Cylinder, Wedge};
use polyonga_core::geometry::{BooleanOp, Mesh, Shape};
use polyonga_core::{Document, Evaluator, Hole, HoleKind, Instance, Object, ObjectId, Spot, Surface, Transform};

fn doc(shape: Shape, transform: Transform) -> (Document, ObjectId) {
    let mut doc = Document::default();
    let id = doc.add(Object { transform, ..Object::new("wall", Some(shape)) }).unwrap();
    (doc, id)
}

fn wall(size: Vec3) -> (Document, ObjectId) {
    doc(Shape::Box(BoxShape { size }), Transform::default())
}

fn instance(doc: &Document, id: ObjectId) -> Instance {
    Evaluator::default().scene(doc).into_iter().find(|i| i.id == id).unwrap()
}

/// The place that a ray against `normal` reaches.
fn spot(doc: &Document, id: ObjectId, hole: &Hole, point: Vec3, step: Option<f32>, can_shrink: bool) -> Spot {
    let instance = instance(doc, id);
    let local = instance.world.inverse().transform_point3(point);
    let near = instance.mesh.tree().nearest(local, None, |_| 0.0).unwrap();
    Surface::new(&instance).spot(hole, near.face, instance.world.transform_point3(near.point), step, can_shrink)
}

/// The finished wall in the world.
fn result(doc: &Document, id: ObjectId) -> Mesh {
    let instance = instance(doc, id);
    assert_eq!(instance.mesh.error, None);
    let mut mesh = instance.mesh.mesh.clone();
    mesh.transform(instance.world);
    let report = check(&mesh);
    assert!(report.is_clean(), "{report:?}");
    mesh
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-3
}

#[test]
fn every_kind_goes_through_every_side() {
    for kind in HoleKind::ALL {
        for normal in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let (mut doc, id) = wall(Vec3::splat(4.0));
            let hole = Hole { lift: Some(0.5), ..Hole::new(kind) };
            let place = vec3(0.0, 2.0, 0.0) + normal * 2.0;
            let spot = spot(&doc, id, &hole, place, None, false);
            assert!(spot.fits && close(spot.thickness, 4.0), "{kind:?} {normal}: {spot:?}");
            assert!((spot.wall.normal - normal).length() < 1e-5);
            assert!((spot.wall.right.cross(spot.wall.up) - normal).length() < 1e-5, "not mirrored");
            doc.cut_hole(&spot, "hole").unwrap();
            let outline = hole.outline();
            let area: f32 = (0..outline.len()).map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()])).sum();
            let volume = result(&doc, id).volume();
            assert!((volume - (64.0 - area * 2.0)).abs() < 0.02, "{kind:?} {normal}: {volume}, {area}");
        }
    }
}

#[test]
fn a_door_reaches_the_bottom() {
    for kind in [HoleKind::Door, HoleKind::Arched] {
        let (mut doc, id) = wall(vec3(4.0, 2.5, 0.2));
        let spot = spot(&doc, id, &Hole::new(kind), vec3(0.8, 1.2, 0.1), Some(0.1), false);
        let [left, right, bottom, top] = spot.gaps();
        let width = spot.hole.width;
        assert!(close(bottom, 0.0) && close(top, 2.5 - spot.hole.height) && close(left + right, 4.0 - width));
        assert!(close((left * 10.0).fract().min(1.0 - (left * 10.0).fract()), 0.0), "{left}");
        let hole = doc.cut_hole(&spot, "door").unwrap();
        let mesh = result(&doc, id);
        // Nothing of the wall is left below the door.
        let is_inside = |p: &&Vec3| p.y < 1e-3 && (p.x - spot.center.x).abs() < width * 0.5 - 1e-3;
        assert_eq!(mesh.positions.iter().filter(is_inside).count(), 0);
        assert!(mesh.volume() < 4.0 * 2.5 * 0.2 - 0.3);
        // The hole is an object of its own; without it the wall is whole again.
        assert_eq!(doc.get(hole).unwrap().parent, Some(id));
        doc.delete(&[hole]).unwrap();
        assert!(close(result(&doc, id).volume(), 2.0));
    }
}

#[test]
fn only_the_near_wall_of_a_room_gets_a_hole() {
    let (mut doc, id) = wall(vec3(4.0, 3.0, 4.0));
    let inside = Object::new("room", Some(Shape::Box(BoxShape { size: vec3(3.6, 2.6, 3.6) })));
    let inside = doc.add(Object { transform: Transform::at(vec3(0.0, 0.2, 0.0)), ..inside }).unwrap();
    doc.boolean(id, inside, BooleanOp::Subtract).unwrap();
    let window = Hole::new(HoleKind::Window);
    let first = spot(&doc, id, &window, vec3(0.9, 1.5, 2.0), None, false);
    assert!(close(first.thickness, 0.2), "{}", first.thickness);
    doc.cut_hole(&first, "window").unwrap();
    // The next one overlaps the first, where the ray would reach the wall at the back.
    let second = spot(&doc, id, &window, vec3(-0.1, 1.5, 2.0), None, false);
    assert!(close(second.thickness, 0.2), "{}", second.thickness);
    assert!(close(second.wall.room().x, 4.0), "the first hole is no edge of the wall");
    doc.cut_hole(&second, "window").unwrap();
    let mesh = result(&doc, id);
    let volume = 48.0 - 3.6 * 2.6 * 3.6 - 0.2 * 1.0 * 2.2;
    assert!((mesh.volume() - volume).abs() < 0.01, "{} {volume}", mesh.volume());
}

#[test]
fn a_depth_makes_a_niche() {
    let (mut doc, id) = wall(vec3(4.0, 3.0, 0.5));
    let hole = Hole { depth: Some(0.2), ..Hole::new(HoleKind::Window) };
    let place = spot(&doc, id, &hole, vec3(0.0, 1.5, 0.25), None, false);
    doc.cut_hole(&place, "niche").unwrap();
    let mesh = result(&doc, id);
    assert!(close(mesh.volume(), 6.0 - 1.2 * 0.2), "{}", mesh.volume());
}

#[test]
fn small_walls_get_small_holes() {
    let (mut doc, id) = wall(Vec3::ONE);
    let door = Hole::new(HoleKind::Door);
    let point = vec3(0.1, 0.5, 0.5);
    let large = spot(&doc, id, &door, point, None, false);
    assert!(!large.fits);
    assert_eq!(doc.cut_hole(&large, "door").unwrap_err(), "the hole does not fit on this side");
    let small = spot(&doc, id, &door, point, None, true);
    assert!(small.fits && small.hole.height <= 0.8 && close(small.hole.width / small.hole.height, 0.45), "{small:?}");
    doc.cut_hole(&small, "door").unwrap();
    result(&doc, id);
}

#[test]
fn stays_inside_and_likes_the_middle() {
    let (doc, id) = wall(vec3(4.0, 3.0, 0.2));
    let window = Hole::new(HoleKind::Window);
    let gaps = |x: f32, y: f32| spot(&doc, id, &window, vec3(x, y, 0.1), Some(0.25), false).gaps();
    let corner = gaps(1.99, 2.99);
    assert!(corner.iter().all(|&g| g > 0.009), "{corner:?}");
    let middle = gaps(0.09, 1.42);
    assert!(close(middle[0], middle[1]) && close(middle[2], middle[3]), "{middle:?}");
}

#[test]
fn works_on_turned_stretched_and_round_shapes() {
    let turned = Transform { position: vec3(3.0, 1.0, -2.0), rotation: vec3(0.0, 30.0, 0.0), scale: Vec3::splat(2.0) };
    let (mut doc1, id) = doc(Shape::Box(BoxShape { size: vec3(2.0, 1.5, 0.2) }), turned);
    let front = turned.matrix().transform_point3(vec3(0.2, 0.7, 0.1));
    let place = spot(&doc1, id, &Hole::new(HoleKind::Round), front, None, false);
    assert!(close(place.thickness, 0.4));
    doc1.cut_hole(&place, "hole").unwrap();
    let area = 16.0 * 0.5 * 0.09 * (std::f32::consts::TAU / 16.0).sin();
    assert!((result(&doc1, id).volume() - (4.8 - area * 0.4)).abs() < 5e-3);

    // The slope of a stretched wedge: a turned box inside of it would be skewed.
    let stretched = Transform { scale: vec3(3.0, 1.0, 2.0), ..Default::default() };
    let (mut doc2, id) = doc(Shape::Wedge(Wedge { size: vec3(1.0, 2.0, 1.0) }), stretched);
    let slope = instance(&doc2, id);
    let face = (0..slope.mesh.mesh.faces.len()).find(|&f| {
        let n = slope.mesh.mesh.face_normal(f);
        n.y > 0.1 && n.y < 0.99
    });
    let middle = slope.world.transform_point3(slope.mesh.mesh.face_center(face.unwrap()));
    let hole = Hole { width: 0.5, height: 0.5, depth: Some(0.2), ..Hole::new(HoleKind::Window) };
    let before = result(&doc2, id).volume();
    let place = spot(&doc2, id, &hole, middle, None, false);
    doc2.cut_hole(&place, "skylight").unwrap();
    let cut = before - result(&doc2, id).volume();
    assert!((cut - 0.05).abs() < 2e-3, "{cut}");

    let tower = Cylinder { radius: 2.0, top_radius: 2.0, height: 4.0, sides: 16 };
    let (mut doc3, id) = doc(Shape::Cylinder(tower), Transform::default());
    let place = spot(&doc3, id, &Hole::new(HoleKind::Window), vec3(0.0, 2.0, 2.0), None, false);
    assert!(place.fits && place.thickness > 3.8, "{place:?}");
    let before = result(&doc3, id).volume();
    doc3.cut_hole(&place, "window").unwrap();
    assert!(result(&doc3, id).volume() < before - 4.0);
}

#[test]
fn tells_about_open_shapes() {
    let mut mesh = Shape::Box(BoxShape { size: Vec3::splat(3.0) }).build();
    let (whole, id) = doc(Shape::Mesh(mesh.clone().into()), Transform::default());
    assert!(!Surface::new(&instance(&whole, id)).is_open);
    mesh.faces.pop();
    let (open, id) = doc(Shape::Mesh(mesh.into()), Transform::default());
    assert!(Surface::new(&instance(&open, id)).is_open);
}
