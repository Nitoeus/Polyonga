//! Undo has no step limit, also when old steps move to the disk.

use glam::Vec3;
use polyonga_core::geometry::Shape;
use polyonga_core::history::{History, Snapshot};
use polyonga_core::*;

fn shape(kind: &str) -> Shape {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap()
}

#[test]
fn thousands_of_steps_can_be_undone() {
    let mut session = Session::default();
    let id = session.edit(|doc| doc.add(Object::new("a", Some(shape("box"))))).unwrap();
    let first = session.doc().clone();
    for i in 1..=3000 {
        session.edit(|doc| doc.set_transform(id, Transform::at(Vec3::X * i as f32))).unwrap();
    }
    let last = session.doc().clone();
    for _ in 0..3000 {
        assert!(session.undo());
    }
    assert_eq!(session.doc(), &first);
    while session.redo() {}
    assert_eq!(session.doc(), &last);
}

#[test]
fn big_steps_move_to_the_disk_and_back() {
    let mut doc = Document::default();
    let mesh = shape("icosphere").build();
    let ids: Vec<_> =
        (0..3).map(|i| doc.add(Object::new(format!("{i}"), Some(Shape::Mesh(mesh.clone().into())))).unwrap()).collect();
    let mut states = vec![doc.clone()];
    for i in 1..40u32 {
        // The first object is deleted halfway.
        let id = if i < 20 { ids[i as usize % 3] } else { ids[1 + i as usize % 2] };
        if let Some(Shape::Mesh(mesh)) = &mut doc.get_mut(id).unwrap().shape {
            mesh.positions.iter_mut().for_each(|p| *p += Vec3::new(0.1, 1.0 / 3.0, -0.7) * i as f32);
        }
        if i == 20 {
            doc.delete(&[ids[0]]).unwrap();
            doc.add(Object::new("late", Some(shape("gear")))).unwrap();
        }
        if i % 3 == 0 && i > 20 {
            doc.name = format!("name {i}");
            doc.palette.resolve(&format!("#0102{i:02}")).unwrap();
        }
        states.push(doc.clone());
    }
    let mut history = History::with_budget(40_000);
    for (i, doc) in states.iter().enumerate() {
        history.push(Snapshot { doc: doc.clone(), revision: i as u64 });
    }
    assert!(history.on_disk() > 5, "only {} steps are on the disk", history.on_disk());
    assert_eq!(history.len(), states.len());
    assert!(history.contains(0));
    // Back a little, forward on another way, and then back to the start.
    for i in (10..states.len()).rev() {
        let step = history.pop().unwrap();
        assert_eq!((step.revision, &step.doc), (i as u64, &states[i]));
    }
    for (i, doc) in states.iter().enumerate().skip(10) {
        history.push(Snapshot { doc: doc.clone(), revision: i as u64 });
    }
    for i in (0..states.len()).rev() {
        let step = history.pop().unwrap();
        assert_eq!((step.revision, &step.doc), (i as u64, &states[i]), "step {i}");
    }
    assert!(history.pop().is_none());
    assert_eq!(history.on_disk(), 0);
}
