//! Editing meshes below their modifiers.

use polyonga_core::geometry::csg::BooleanOp;
use polyonga_core::geometry::{Axis, Mesh, MeshOp, Modifier, Shape};
use polyonga_core::{Document, Evaluated, Evaluator, Object, ObjectId, ObjectModifier, project};

fn mesh(doc: &Document, id: ObjectId) -> &Mesh {
    match &doc.get(id).unwrap().shape {
        Some(Shape::Mesh(mesh)) => mesh,
        other => panic!("not a mesh: {other:?}"),
    }
}

#[test]
fn every_shape_looks_the_same_when_it_becomes_editable() {
    for shape in Shape::all() {
        for centered in [false, true] {
            let mut doc = Document::default();
            let mut object = Object::new("thing", Some(shape.clone()));
            object.centered = centered;
            object.modifiers = vec![
                ObjectModifier::Geometry(Modifier::Mirror { axis: Axis::X, offset: 2.0 }),
                ObjectModifier::Geometry(Modifier::RadialArray { count: 3, axis: Axis::Y, radius: 1.0 }),
            ];
            let id = doc.add(object).unwrap();
            let before = doc.get(id).unwrap().clone();
            let looks = |doc: &Document| {
                let result = Evaluator::default().object(doc, id);
                (result.mesh.positions.clone(), result.swatches.clone())
            };
            let expected = looks(&doc);
            doc.begin_mesh_edit(id).unwrap();
            assert_eq!(looks(&doc), expected, "{}", shape.kind());
            assert_eq!(doc.get(id).unwrap().modifiers.len(), 2);

            // The edited mesh lies on the first copy that the modifiers make.
            let offset = doc.get(id).unwrap().mesh_offset();
            let base = Evaluated::base(doc.get(id).unwrap());
            for p in &base.mesh.positions {
                assert!(expected.0.iter().any(|q| q.distance(*p + offset) < 1e-4), "{} {offset}", shape.kind());
            }

            let faces = vec![0];
            doc.edit_mesh(id, &MeshOp::ExtrudeFaces { faces, distance: 0.1 }).unwrap();
            assert_ne!(looks(&doc), expected);
            let again = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
            assert_eq!(again.objects(), doc.objects());
            doc.back_to_shape(id).unwrap();
            assert_eq!(**doc.get(id).unwrap(), *before);
            assert!(doc.back_to_shape(id).is_err());
        }
    }
}

#[test]
fn booleans_keep_cutting_an_edited_mesh() {
    let mut doc = Document::default();
    let target = doc.add(Object::new("block", Some(Shape::Box(Default::default())))).unwrap();
    let mut hole = Object::new("hole", Some(Shape::Cylinder(Default::default())));
    hole.transform.scale = glam::vec3(0.4, 3.0, 0.4);
    hole.transform.position.y = -1.0;
    let hole = doc.add(hole).unwrap();
    doc.boolean(target, hole, BooleanOp::Subtract).unwrap();
    doc.begin_mesh_edit(target).unwrap();
    let mut evaluator = Evaluator::default();
    let before = evaluator.object(&doc, target).mesh.volume();
    let top = (0..6).find(|&f| mesh(&doc, target).face_normal(f).y > 0.9).unwrap();
    doc.edit_mesh(target, &MeshOp::ExtrudeFaces { faces: vec![top], distance: 1.0 }).unwrap();
    let result = evaluator.object(&doc, target);
    assert!((result.mesh.volume() / before - 2.0).abs() < 1e-3, "the hole goes through the new part as well");
    assert!(doc.get(hole).is_some());
    doc.make_editable(target, &result).unwrap();
    assert!(doc.get(hole).is_none() && doc.get(target).unwrap().source.is_none());
}

#[test]
fn sharp_marks_are_saved() {
    let mut doc = Document::default();
    let id = doc.add(Object::new("block", Some(Shape::Box(Default::default())))).unwrap();
    doc.begin_mesh_edit(id).unwrap();
    assert!(!project::to_json(&doc).unwrap().contains("sharp"));
    let &[a, b, ..] = &mesh(&doc, id).faces[0].verts[..] else { panic!("a face has corners") };
    let edge = (a.min(b), a.max(b));
    doc.edit_mesh(id, &MeshOp::MarkEdges { edges: vec![edge], sharp: true }).unwrap();
    let again = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(mesh(&again, id).sharp.iter().copied().collect::<Vec<_>>(), [edge]);
}
