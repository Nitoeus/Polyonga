//! Shape keys: other forms of a mesh, and their way through edits, clips and files.

use glam::{Vec3, vec3};
use polyonga_core::geometry::bake::Progress;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{Axis, Mesh, MeshOp, Modifier, Shape};
use polyonga_core::object::{Object, ObjectModifier, Transform};
use polyonga_core::project::{from_json, to_json};
use polyonga_core::{BakeJob, BakeOptions, Document, Evaluator, ObjectId, Session};

/// A box of two meters that stands on the ground, with its points in one list.
fn scene(modifiers: Vec<Modifier>) -> (Session, ObjectId) {
    let mut session = Session::default();
    let mut object = Object::new("head", Some(Shape::Box(BoxShape { size: Vec3::splat(2.0) })));
    object.modifiers = modifiers.into_iter().map(ObjectModifier::Geometry).collect();
    let id = session.edit(|doc| doc.add(object)).unwrap();
    (session, id)
}

fn mesh(doc: &Document, id: ObjectId) -> Mesh {
    match &doc.get(id).unwrap().shape {
        Some(Shape::Mesh(mesh)) => Mesh::clone(mesh),
        other => panic!("not a mesh: {other:?}"),
    }
}

/// Moves the points above the middle while a key is edited.
fn raise(session: &mut Session, id: ObjectId, by: Vec3) {
    let edit = |doc: &mut Document| {
        let mut mesh = mesh(doc, id);
        mesh.positions.iter_mut().filter(|p| p.y > 1.0).for_each(|p| *p += by);
        doc.get_mut(id)?.shape = Some(Shape::Mesh(mesh.into()));
        Ok(())
    };
    session.edit(edit).unwrap();
}

/// Adds a key that lifts the upper half.
fn tall(session: &mut Session, id: ObjectId) {
    session.edit(|doc| doc.add_morph(id, " tall ")).unwrap();
    session.edit(|doc| doc.edit_morph(id, Some("tall"))).unwrap();
    raise(session, id, Vec3::Y);
    session.edit(|doc| doc.edit_morph(id, None)).unwrap();
}

fn height(session: &Session, id: ObjectId) -> f32 {
    Evaluator::default().bounds(session.doc(), &[id]).max.y
}

#[test]
fn a_key_is_edited_like_any_mesh_and_shown_by_its_value() {
    let (mut session, id) = scene(vec![]);
    session.edit(|doc| doc.add_morph(id, "tall")).unwrap();
    let rest = session.doc().clone();
    assert!(session.doc().get(id).unwrap().morphs()[0].is_empty());
    assert!(session.edit(|doc| doc.add_morph(id, "tall")).is_err());

    session.edit(|doc| doc.edit_morph(id, Some("tall"))).unwrap();
    raise(&mut session, id, Vec3::Y);
    assert_eq!(height(&session, id), 3.0, "the key itself is shown while it is edited");
    assert_eq!(session.doc().edited_morph(), Some(id));
    assert_eq!(mesh(&session.doc().at_rest(), id), mesh(&rest, id));
    session.edit(|doc| doc.edit_morph(id, None)).unwrap();
    assert_eq!((mesh(session.doc(), id), height(&session, id)), (mesh(&rest, id), 2.0));

    for (value, wanted) in [(0.5, 2.5), (1.0, 3.0), (0.0, 2.0)] {
        session.edit(|doc| doc.set_morph(id, "tall", value)).unwrap();
        assert_eq!(height(&session, id), wanted);
    }
    // Changes of the rest go through all keys.
    raise(&mut session, id, Vec3::Y * 0.25);
    session.edit(|doc| doc.set_morph(id, "tall", 1.0)).unwrap();
    assert_eq!(height(&session, id), 3.25);
    while session.undo() {}
    assert!(session.doc().is_empty());
}

#[test]
fn new_points_follow_the_surface_around_them() {
    let (mut session, id) = scene(vec![]);
    tall(&mut session, id);
    let top = mesh(session.doc(), id);
    let top = (0..top.faces.len()).find(|&f| top.face_normal(f).y > 0.9).unwrap();
    let op = MeshOp::InsetFaces { faces: vec![top], amount: 0.3, together: false };
    session.edit(|doc| doc.edit_mesh(id, &op).map(drop)).unwrap();
    let object = session.doc().get(id).unwrap().clone();
    let now = mesh(session.doc(), id);
    assert!(now.positions.len() > 8);
    for (p, m) in now.positions.iter().zip(object.morphs()[0].moves.iter()) {
        let wanted = if p.y > 1.0 { Vec3::Y } else { Vec3::ZERO };
        assert!(m.distance(wanted) < 1e-5, "{p}: {m}");
    }

    // The same while the key is edited: the rest gets the new points, too.
    session.edit(|doc| doc.edit_morph(id, Some("tall"))).unwrap();
    let op = MeshOp::InsetFaces { faces: vec![top], amount: 0.1, together: false };
    session.edit(|doc| doc.edit_mesh(id, &op).map(drop)).unwrap();
    session.edit(|doc| doc.edit_morph(id, None)).unwrap();
    assert!(mesh(session.doc(), id).positions.len() > now.positions.len());
    assert!((height(&session, id) - 2.0).abs() < 1e-5);
    session.edit(|doc| doc.set_morph(id, "tall", 1.0)).unwrap();
    assert!((height(&session, id) - 3.0).abs() < 1e-5);
}

#[test]
fn modifiers_work_on_keys_and_can_be_applied() {
    let mirror = Modifier::Mirror { axis: Axis::X, offset: 3.0 };
    let (mut session, id) = scene(vec![mirror, Modifier::Subdivide { levels: 1, smooth: true, crease: 0.0 }]);
    session.edit(|doc| doc.add_morph(id, "side")).unwrap();
    session.edit(|doc| doc.edit_morph(id, Some("side"))).unwrap();
    raise(&mut session, id, Vec3::X);
    session.edit(|doc| doc.edit_morph(id, None)).unwrap();
    session.edit(|doc| doc.set_morph(id, "side", 1.0)).unwrap();
    let mut evaluator = Evaluator::default();
    let shown = evaluator.posed(session.doc(), id).mesh.clone();
    let finished = evaluator.finished(session.doc(), id);
    session.edit(|doc| doc.make_editable(id, &finished)).unwrap();
    assert!(session.doc().get(id).unwrap().modifiers.is_empty());
    let applied = evaluator.posed(session.doc(), id).mesh.clone();
    let worst = shown.positions.iter().zip(&applied.positions).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
    assert!(shown.has_same_faces(&applied) && worst < 1e-5, "{worst}");
}

#[test]
fn the_other_side_gets_its_own_key() {
    let (mut session, id) = scene(vec![]);
    session.edit(|doc| doc.add_morph(id, "eyeLeft")).unwrap();
    session.edit(|doc| doc.edit_morph(id, Some("eyeLeft"))).unwrap();
    session
        .edit(|doc| {
            let mut mesh = mesh(doc, id);
            mesh.positions.iter_mut().filter(|p| p.x > 0.0 && p.y > 1.0).for_each(|p| *p += vec3(0.5, 1.0, 0.0));
            doc.get_mut(id)?.shape = Some(Shape::Mesh(mesh.into()));
            Ok(())
        })
        .unwrap();
    let other = polyonga_core::rig::other_shape("eyeLeft").unwrap();
    assert_eq!(other, "eyeRight");
    session.edit(|doc| doc.mirror_morph(id, "eyeLeft", &other, Axis::X)).unwrap();
    let object = session.doc().get(id).unwrap();
    assert!(object.active_morph().is_none());
    for (p, m) in mesh(session.doc(), id).positions.iter().zip(object.morphs()[1].moves.iter()) {
        let wanted = if p.x < 0.0 && p.y > 1.0 { vec3(-0.5, 1.0, 0.0) } else { Vec3::ZERO };
        assert_eq!(*m, wanted, "{p}");
    }
}

#[test]
fn keys_are_saved_copied_and_linked() {
    let (mut session, id) = scene(vec![]);
    tall(&mut session, id);
    session.edit(|doc| doc.set_morph(id, "tall", 0.5)).unwrap();
    let copy = session.edit(|doc| doc.duplicate_linked(&[id])).unwrap()[0];
    session.edit(|doc| doc.edit_morph(id, Some("tall"))).unwrap();
    raise(&mut session, id, Vec3::Y);
    let text = to_json(session.doc()).unwrap();
    assert!(text.contains("\"version\":8"));
    assert_eq!(&from_json(&text).unwrap(), session.doc());
    session.edit(|doc| doc.edit_morph(id, None)).unwrap();
    assert_eq!((height(&session, id), height(&session, copy)), (3.0, 3.0));

    // Damaged keys do not stop the project from opening.
    let text = to_json(session.doc()).unwrap().replacen("\"moves\":[[", "\"moves\":[[0.0,0.0,0.0],[", 1);
    let doc = from_json(&text).unwrap();
    assert!(doc.objects().iter().any(|o| o.morphs().is_empty()));
}

#[test]
fn clips_move_keys_by_their_name() {
    let (mut session, id) = scene(vec![]);
    tall(&mut session, id);
    let mut evaluator = Evaluator::default();
    session.edit(|doc| doc.add_rig(&[id], Template::Chain(1), "model", &mut evaluator).map(drop)).unwrap();
    let key = |frame, value| {
        move |doc: &mut Document| doc.edit_rig(id, |rig| rig.key_shape("blink", frame, "tall", value).map(drop))
    };
    session.edit(|doc| doc.edit_rig(id, |rig| rig.add_clip("blink"))).unwrap();
    session.edit(key(0, 0.0)).unwrap();
    session.edit(key(10, 1.0)).unwrap();
    session.edit(|doc| doc.set_morph(id, "tall", 0.25)).unwrap();
    assert_eq!(height(&session, id), 2.25, "the value of the project");

    let doc = from_json(&to_json(session.doc()).unwrap()).unwrap();
    assert_eq!(&doc, session.doc());
    let (root, rig) = doc.rig_of(id).unwrap();
    let clip = rig.clip("blink").unwrap();
    let at = |evaluator: &mut Evaluator, frame: f32| {
        let pose = rig.at_frame(clip, frame).into();
        evaluator.posed_as(&doc, id, root, &pose).mesh.bounds().max.y
    };
    assert_eq!((at(&mut evaluator, 0.0), at(&mut evaluator, 10.0)), (2.0, 3.0));
    let half = at(&mut evaluator, 5.0);
    assert!(half > 2.4 && half < 2.6, "{half}");
    assert!(clip.seam().is_smooth());

    session.edit(|doc| doc.rename_morph(id, "tall", "long")).unwrap();
    let (_, rig) = session.doc().rig_of(id).unwrap();
    assert!(rig.find_shape("long").is_some() && rig.find_shape("tall").is_none());
    session.edit(|doc| doc.delete_morph(id, "long")).unwrap();
    let (_, rig) = session.doc().rig_of(id).unwrap();
    assert!(rig.shapes().is_empty() && rig.clip("blink").unwrap().tracks().is_empty());
    assert!(session.doc().get(id).unwrap().morphs.is_none());
}

#[test]
fn bones_and_keys_work_together() {
    let (mut session, id) = scene(vec![]);
    session.edit(|doc| doc.set_transform(id, Transform::at(vec3(4.0, 0.0, 0.0)))).unwrap();
    tall(&mut session, id);
    let mut evaluator = Evaluator::default();
    session.edit(|doc| doc.add_rig(&[id], Template::Chain(1), "model", &mut evaluator).map(drop)).unwrap();
    session
        .edit(|doc| {
            doc.edit_rig(id, |rig| {
                let bone = rig.bones()[0].id;
                rig.shift(bone, vec3(0.0, 0.0, 5.0))
            })
        })
        .unwrap();
    for value in [0.0, 1.0, 0.5] {
        session.edit(|doc| doc.set_morph(id, "tall", value)).unwrap();
        let bounds = evaluator.bounds(session.doc(), &[id]);
        assert!((bounds.max - vec3(5.0, 2.0 + value, 6.0)).length() < 1e-4, "{bounds:?}");
    }
}
#[test]
fn saved_parts_and_baked_models_keep_their_keys() {
    let (mut session, id) = scene(vec![]);
    tall(&mut session, id);
    session.edit(|doc| doc.set_morph(id, "tall", 0.5)).unwrap();
    let mut evaluator = Evaluator::default();
    session.edit(|doc| doc.edit_morph(id, Some("tall"))).unwrap();
    let spec = session.doc().to_spec(id, &mut evaluator).unwrap();
    session.edit(|doc| doc.edit_morph(id, None)).unwrap();
    let part = session.edit(|doc| doc.add_spec(&spec, None)).unwrap();
    assert_eq!(height(&session, part), 2.5);

    session.edit(|doc| doc.set_transform(part, Transform::at(vec3(5.0, 0.0, 0.0)))).unwrap();
    let job =
        BakeJob::new(session.doc(), &[id, part], BakeOptions { size: 512, ..BakeOptions::default() }, &mut evaluator);
    let baked = job.unwrap().run(&Progress::default()).unwrap();
    let one = session.edit(|doc| doc.add_baked("both", baked)).unwrap();
    assert_eq!(session.doc().get(one).unwrap().morphs().len(), 1);
    assert_eq!(height(&session, one), 2.5);
    session.edit(|doc| doc.set_morph(one, "tall", 1.0)).unwrap();
    assert_eq!(height(&session, one), 3.0);
}
