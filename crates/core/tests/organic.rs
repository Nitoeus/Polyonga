//! Soft booleans, simplifying and sculpting inside of a project.

use glam::{Vec3, vec3};
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::csg::BooleanOp;
use polyonga_core::geometry::{Axis, Brush, Modifier, Shape};
use polyonga_core::history::{History, Snapshot};
use polyonga_core::sculpt::Stroke;
use polyonga_core::{Document, Evaluator, Object, ObjectId, ObjectModifier, ObjectSpec, project};

fn shape(kind: &str) -> Shape {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap()
}

fn plain(kind: &str, detail: f32) -> (Document, ObjectId) {
    let mut doc = Document::default();
    let id = doc.add(Object::new(kind, Some(shape(kind)))).unwrap();
    doc.begin_mesh_edit(id).unwrap();
    doc.remesh(id, detail).unwrap();
    (doc, id)
}

fn stroke(brush: Brush, point: Vec3) -> Stroke {
    Stroke { brush, points: vec![point], radius: 0.3, strength: 1.0, invert: false, offset: Vec3::ZERO }
}

#[test]
fn old_files_keep_their_modifiers() {
    let old: ObjectModifier = serde_json::from_str(r#"{"type":"subdivide","levels":2}"#).unwrap();
    assert_eq!(old, ObjectModifier::Geometry(Modifier::Subdivide { levels: 2, smooth: false, crease: 0.0 }));
    assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"type":"subdivide","levels":2}"#);
    let text = r#"{"type":"boolean","op":"union","operand":7}"#;
    let old: ObjectModifier = serde_json::from_str(text).unwrap();
    assert_eq!(serde_json::to_string(&old).unwrap(), text);
}

#[test]
fn a_seam_becomes_soft_and_sharp_again() {
    let mut doc = Document::default();
    let target = doc.add(Object::new("a", Some(shape("box")))).unwrap();
    let mut ball = Object::new("b", Some(shape("sphere")));
    ball.transform.position = vec3(0.0, 0.8, 0.0);
    let ball = doc.add(ball).unwrap();
    doc.boolean(target, ball, BooleanOp::Union).unwrap();
    let mut evaluator = Evaluator::default();
    let sharp = evaluator.object(&doc, target);
    doc.soften(target, ball, 0.25, 0.0).unwrap();
    let soft = evaluator.object(&doc, target);
    assert_eq!(soft.error, None);
    assert!(check(&soft.mesh).is_clean());
    assert!(soft.mesh.volume() > sharp.mesh.volume() * 1.005, "the seam is filled");

    let again = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(again.objects(), doc.objects());
    let spec = doc.to_spec(target, &mut evaluator).unwrap();
    assert_eq!(spec.join[0].blend, 0.25);
    let spec: ObjectSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
    let mut other = Document::default();
    let copy = other.add_spec(&spec, None).unwrap();
    assert_eq!(Evaluator::default().object(&other, copy).mesh, soft.mesh);

    // Impossible settings still show the shapes, with a sharp seam.
    doc.soften(target, ball, 0.25, 0.0001).unwrap();
    let failed = evaluator.object(&doc, target);
    assert!(failed.error.is_some());
    assert_eq!(failed.mesh, sharp.mesh);
    doc.soften(target, ball, 0.0, 0.0).unwrap();
    assert_eq!(evaluator.object(&doc, target).mesh, sharp.mesh);
    assert!(doc.soften(target, ball, -1.0, 0.0).is_err() && doc.soften(ball, target, 1.0, 0.0).is_err());
}

#[test]
fn simplifying_tells_how_much_is_left() {
    let mut doc = Document::default();
    let mut object = Object::new("a", Some(shape("sphere")));
    object.modifiers = vec![
        ObjectModifier::Geometry(Modifier::Subdivide { levels: 2, smooth: true, crease: 0.0 }),
        ObjectModifier::Geometry(Modifier::Decimate { ratio: 0.25, keep_colors: true }),
    ];
    let id = doc.add(object).unwrap();
    let result = Evaluator::default().object(&doc, id);
    let (before, after) = result.reduced.unwrap();
    assert_eq!(after, result.mesh.triangle_count());
    assert!((after as f32 / before as f32 - 0.25).abs() < 0.02, "{before} {after}");
}

#[test]
fn an_even_surface_has_the_real_size() {
    let mut doc = Document::default();
    let mut object = Object::new("a", Some(shape("box")));
    object.transform.scale = vec3(4.0, 1.0, 1.0);
    let id = doc.add(object).unwrap();
    assert!(doc.remesh(id, 0.1).is_err(), "a shape is not a mesh yet");
    doc.begin_mesh_edit(id).unwrap();
    doc.remesh(id, 0.1).unwrap();
    let mesh = doc.plain_mesh(id).unwrap();
    assert!(check(mesh).is_clean());
    let unit = doc.unit_lengths(id);
    let lengths = mesh
        .faces
        .iter()
        .flat_map(|f| f.edges())
        .map(|(a, b)| ((mesh.positions[a as usize] - mesh.positions[b as usize]) * unit).length());
    let longest = lengths.fold(0.0, f32::max);
    assert!((0.08..0.25).contains(&longest), "{longest}");
}

#[test]
fn strokes_shape_both_sides() {
    let (mut doc, id) = plain("sphere", 0.05);
    let before = doc.plain_mesh(id).unwrap().clone();
    let at = before.bounds().center() + Vec3::X * before.bounds().size().x * 0.5;
    doc.sculpt(id, &[stroke(Brush::Inflate, at)], Some(Axis::X)).unwrap();
    let after = doc.plain_mesh(id).unwrap();
    assert!(check(after).is_clean());
    let (low, high) = (before.bounds().min.x - after.bounds().min.x, after.bounds().max.x - before.bounds().max.x);
    assert!(high > 0.01 && (high - low).abs() < 1e-3, "{low} {high}");

    let pull = Stroke { offset: vec3(0.0, 0.5, 0.0), ..stroke(Brush::Grab, Vec3::Y * 9.0) };
    let top = after.bounds().max.y;
    doc.sculpt(id, &[pull], None).unwrap();
    assert!((doc.plain_mesh(id).unwrap().bounds().max.y - top - 0.5).abs() < 0.03);
    let wrong = Stroke { radius: 0.0, ..stroke(Brush::Smooth, at) };
    assert!(doc.sculpt(id, &[wrong], None).unwrap_err().starts_with("stroke 1"));
}

#[test]
fn strokes_come_back_from_the_disk() {
    let (mut doc, id) = plain("sphere", 0.1);
    let mut history = History::with_budget(30_000);
    let mut states = Vec::new();
    for i in 0..12 {
        if i == 6 {
            doc.get_mut(id).unwrap().name = "renamed".into();
        }
        let angle = i as f32;
        let at = vec3(angle.cos(), 0.5, angle.sin());
        doc.sculpt(id, &[stroke(Brush::Inflate, at)], None).unwrap();
        states.push(doc.clone());
        history.push(Snapshot { doc: doc.clone(), revision: i });
    }
    assert!(history.on_disk() > 5);
    for state in states.iter().rev() {
        assert_eq!(&history.pop().unwrap().doc, state);
    }
}
