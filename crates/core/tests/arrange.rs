//! Aligning, distributing and measuring objects.

use glam::{Vec3, vec3};
use polyonga_core::geometry::measure::{angle, gaps};
use polyonga_core::geometry::{Axis, Place, Shape};
use polyonga_core::{Document, Evaluator, Object, ObjectId, Transform};

fn row() -> (Document, Vec<ObjectId>) {
    let mut doc = Document::default();
    let mut ids = Vec::new();
    for (x, y, size) in [(0.0, 0.0, 1.0), (1.3, 0.7, 0.5), (4.0, 0.2, 2.0)] {
        let mut object = Object::new("box", Some(Shape::Box(Default::default())));
        object.transform = Transform { scale: Vec3::splat(size), ..Transform::at(vec3(x, y, 0.0)) };
        ids.push(doc.add(object).unwrap());
    }
    (doc, ids)
}

#[test]
fn objects_line_up() {
    let mut evaluator = Evaluator::default();
    for (place, expected) in [(Place::Start, [0.0; 3]), (Place::End, [1.2, 1.7, 0.2])] {
        let (mut doc, ids) = row();
        let boxes = evaluator.boxes(&doc, &ids);
        doc.align(&boxes, Axis::Y, place).unwrap();
        for (id, y) in ids.iter().zip(expected) {
            assert!((doc.get(*id).unwrap().transform.position.y - y).abs() < 1e-5, "{place:?}");
        }
        assert!(doc.align(&boxes[..1], Axis::Y, place).is_err());
    }
}

#[test]
fn gaps_become_equal() {
    let (mut doc, ids) = row();
    let mut evaluator = Evaluator::default();
    let boxes = evaluator.boxes(&doc, &ids);
    doc.distribute(&boxes, Axis::X).unwrap();
    let after: Vec<_> = evaluator.boxes(&doc, &ids).into_iter().map(|b| b.1).collect();
    let (left, right) = (gaps(after[0], after[1]).x, gaps(after[1], after[2]).x);
    assert!((left - right).abs() < 1e-5 && left > 0.0);
    assert_eq!((after[0].min, after[2].max), (boxes[0].1.min, boxes[2].1.max));
    assert!(doc.distribute(&boxes[..2], Axis::X).is_err());
}

#[test]
fn sizes_are_in_meters() {
    let (mut doc, ids) = row();
    let mut evaluator = Evaluator::default();
    let mut turned = doc.get(ids[2]).unwrap().transform;
    turned.rotation.y = 30.0;
    turned.scale.x = -2.0;
    doc.set_transform(ids[2], turned).unwrap();
    let size = evaluator.size(&doc, ids[2]);
    assert!(size.distance(Vec3::splat(2.0)) < 1e-4, "{size}");
    doc.set_size(ids[2], size, vec3(3.0, 0.5, 2.0)).unwrap();
    assert!(evaluator.size(&doc, ids[2]).distance(vec3(3.0, 0.5, 2.0)) < 1e-4);
    assert!(doc.get(ids[2]).unwrap().transform.scale.x < 0.0, "a mirrored object stays mirrored");
    // A group counts everything in it.
    let group = doc.group(&ids[..2], "both", Vec3::ZERO).unwrap();
    let size = evaluator.size(&doc, group);
    assert!((size.x - 2.05).abs() < 1e-4 && (size.y - 1.2).abs() < 1e-4, "{size}");
    assert!(doc.set_size(group, size, Vec3::NAN).is_err());
    assert!((angle(Vec3::X, Vec3::ZERO, Vec3::Y) - 90.0).abs() < 1e-4);
    assert_eq!(angle(Vec3::X, Vec3::X, Vec3::Y), 0.0);
}
