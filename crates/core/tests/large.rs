//! What keeps projects with many objects and big meshes quick.

use glam::Vec3;
use polyonga_core::geometry::{Bounds, DIRECT_SWATCH, Mesh, Shape, SharedMesh};
use polyonga_core::*;

fn mesh(doc: &Document, id: ObjectId) -> &SharedMesh {
    let Some(Shape::Mesh(mesh)) = &doc.get(id).unwrap().shape else { panic!("not a mesh") };
    mesh
}

fn ball() -> Mesh {
    Shape::Icosphere(Default::default()).build()
}

#[test]
fn moving_and_coloring_do_not_copy_a_mesh() {
    let mut session = Session::default();
    let id = session.edit(|doc| doc.add(Object::new("ball", Some(Shape::Mesh(ball().into()))))).unwrap();
    let before = session.doc().clone();
    session.edit(|doc| doc.set_transform(id, Transform::at(Vec3::X))).unwrap();
    session.edit(|doc| doc.get_mut(id).map(|o| o.recolor(vec![3]))).unwrap();
    assert!(mesh(&before, id).is_same(mesh(session.doc(), id)));
    // A change of the mesh itself leaves the earlier state alone.
    let paint = |doc: &mut Document| {
        let Some(Shape::Mesh(mesh)) = &mut doc.get_mut(id)?.shape else { return Err("not a mesh".into()) };
        mesh.faces[0].slot = DIRECT_SWATCH | 5;
        Ok(())
    };
    session.edit(paint).unwrap();
    assert!(mesh(&before, id) != mesh(session.doc(), id) && mesh(&before, id).faces[0].slot == 0);
    session.edit(|doc| doc.get_mut(id).map(|o| o.recolor(vec![4]))).unwrap();
    assert_eq!(mesh(session.doc(), id), mesh(&before, id), "the painted face is colored like the others");
    while session.undo() {}
    assert!(session.doc().is_empty());
}

#[test]
fn a_shared_mesh_is_saved_like_any_other() {
    let shape = Shape::Mesh(ball().into());
    let text = serde_json::to_string(&shape).unwrap();
    assert!(text.starts_with(r#"{"type":"mesh","positions":[["#), "{}", &text[..60]);
    assert_eq!(serde_json::from_str::<Shape>(&text).unwrap(), shape);
}

#[test]
fn objects_are_found_in_any_order() {
    let mut doc = Document::default();
    let ids: Vec<_> = (0..9).map(|i| doc.add(Object::new(format!("{i}"), None)).unwrap()).collect();
    doc.reparent(ids[4], Some(ids[7])).unwrap();
    doc.reparent(ids[2], Some(ids[4])).unwrap();
    // A file from another program may list its objects in any order.
    let mut file = serde_json::to_value(&doc).unwrap();
    file["objects"].as_array_mut().unwrap().rotate_left(5);
    file["objects"].as_array_mut().unwrap().swap(1, 6);
    let mixed: Document = serde_json::from_value(file).unwrap();
    for doc in [&doc, &mixed] {
        for (i, &id) in ids.iter().enumerate() {
            assert_eq!(doc.get(id).unwrap().name, i.to_string());
        }
        assert!(doc.get(ObjectId(99)).is_none());
        let mut below: Vec<_> = doc.subtrees(&[ids[7], ids[0], ids[4]]).into_iter().collect();
        below.sort_unstable();
        assert_eq!(below, [ids[0], ids[2], ids[4], ids[7]]);
        assert_eq!(doc.subtree(ids[7]), [ids[7], ids[4], ids[2]]);
    }
}

#[test]
fn boxes_follow_their_objects() {
    let mut doc = Document::default();
    let id = doc.add(Object::new("ball", Some(Shape::Mesh(ball().into())))).unwrap();
    let mut evaluator = Evaluator::default();
    for step in 0..4 {
        doc.set_transform(id, Transform::at(Vec3::new(step as f32, 0.5, 0.0))).unwrap();
        if step == 2 {
            let Some(Shape::Mesh(mesh)) = &mut doc.get_mut(id).unwrap().shape else { panic!("not a mesh") };
            mesh.positions[0].y += 3.0;
        }
        let scene = evaluator.scene(&doc);
        let points = scene[0].mesh.mesh.positions.iter().map(|&p| scene[0].world.transform_point3(p));
        let expected = Bounds::from_points(points);
        assert_eq!((scene[0].bounds(), scene[0].bounds()), (expected, expected), "step {step}");
    }
}
