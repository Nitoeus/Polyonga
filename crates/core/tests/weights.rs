//! Painted weights and saved poses in projects.

use glam::{Quat, Vec3, vec3};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::rig::{MAX_BONES, WeightTool, Weights};
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::history::{History, Snapshot};
use polyonga_core::library::Library;
use polyonga_core::rig::{RigPainter, WeightStroke};
use polyonga_core::{BoneId, Document, Evaluator, Lang, ObjectId, ObjectModifier, Rig, Session, project};

/// A person with a skeleton.
fn person() -> (Document, ObjectId) {
    let library = Library::load_from("does-not-exist".into());
    let kit = library.kits.iter().find(|k| k.id == "characters").unwrap();
    let part = kit.parts.iter().find(|p| p.id == "person").unwrap();
    let mut doc = Document::default();
    let root = doc.add_part(part, Vec3::ZERO, Lang::En).unwrap();
    doc.add_rig(&[root], Template::Person, "Rig", &mut Evaluator::default()).unwrap();
    (doc, root)
}

fn rig(doc: &Document, root: ObjectId) -> &Rig {
    doc.rig_of(root).unwrap().1
}

fn bone(doc: &Document, root: ObjectId, name: &str) -> BoneId {
    rig(doc, root).find(name).unwrap().id
}

fn stroke(tool: WeightTool, bone: BoneId) -> WeightStroke {
    WeightStroke { tool, bone, radius: 0.12, strength: 1.0, softness: 0.5, both_sides: false }
}

/// Paints one spot of the model at rest and returns the parts that changed.
fn paint(doc: &mut Document, root: ObjectId, stroke: &WeightStroke, at: Vec3) -> Vec<ObjectId> {
    let mut evaluator = Evaluator::default();
    let mut painter = RigPainter::new(doc, root, &mut evaluator).unwrap();
    let space = doc.rig_space(root);
    let spot = painter.closest(space.from_world(at)).unwrap();
    let rig = rig(doc, root).clone();
    painter.stroke(&rig, space.unit, stroke, &spot, &spot).unwrap();
    let parts = painter.finish();
    painter.store(doc, &parts).unwrap();
    painter.keep(doc, &mut evaluator);
    assert!(painter.is_current(doc, &mut evaluator));
    parts
}

fn weights(doc: &Document, id: ObjectId) -> Weights {
    Weights::clone(&Evaluator::default().weights(doc, id).unwrap())
}

fn share(doc: &Document, root: ObjectId, id: ObjectId, name: &str) -> f32 {
    let index = rig(doc, root).index(bone(doc, root, name)).unwrap() as u16;
    let weights = weights(doc, id);
    (0..weights.0.len()).map(|v| weights.share(v, index)).fold(0.0, f32::max)
}

fn are_valid(doc: &Document) -> bool {
    let shapes = doc.objects().iter().filter(|o| !o.is_group());
    shapes.into_iter().all(|o| {
        weights(doc, o.id).0.iter().all(|w| {
            let used = w.iter().filter(|s| s.1 > 0.0).count();
            (w.iter().map(|s| s.1).sum::<f32>() - 1.0).abs() < 1e-4 && (1..=MAX_BONES).contains(&used)
        })
    })
}

/// Middle of the head, in front.
fn face(doc: &Document, root: ObjectId) -> Vec3 {
    let head = rig(doc, root).find("head").unwrap();
    head.head.lerp(head.tail, 0.5) + vec3(0.0, 0.0, 0.3)
}

fn version(doc: &Document) -> u64 {
    let value: serde_json::Value = serde_json::from_str(&project::to_json(doc).unwrap()).unwrap();
    value["version"].as_u64().unwrap()
}

#[test]
fn painted_parts_keep_their_weights() {
    let (mut doc, root) = person();
    let (untouched, old) = (doc.clone(), project::to_json(&doc).unwrap());
    let hand = bone(&doc, root, "left_hand");
    let at = face(&doc, root);
    let parts = paint(&mut doc, root, &stroke(WeightTool::Add, hand), at);
    assert_eq!(parts.len(), 1);
    assert!(share(&untouched, root, parts[0], "left_hand") < 0.01);
    assert!(share(&doc, root, parts[0], "left_hand") > 0.9 && are_valid(&doc));
    let others = doc.objects().iter().filter(|o| !o.is_group() && o.id != parts[0]);
    others.into_iter().for_each(|o| assert_eq!(weights(&doc, o.id), weights(&untouched, o.id)));
    // Saving keeps every number; only such projects get the new version.
    assert_eq!((version(&untouched), version(&doc)), (4, 5));
    let back = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(weights(&back, parts[0]), weights(&doc, parts[0]));
    // Going back to automatic leaves nothing behind.
    doc.follow(&parts, None).unwrap();
    assert_eq!(project::to_json(&doc).unwrap(), old);
}

#[test]
fn both_sides_are_painted_with_their_own_bones() {
    let (mut doc, root) = person();
    let (left, right) = (bone(&doc, root, "left_lower_arm"), bone(&doc, root, "right_lower_arm"));
    let shoulder = rig(&doc, root).get(bone(&doc, root, "left_upper_arm")).unwrap().head;
    let both = WeightStroke { both_sides: true, ..stroke(WeightTool::Add, left) };
    let parts = paint(&mut doc, root, &both, shoulder);
    let mut evaluator = Evaluator::default();
    let mut found = [0.0_f32; 2];
    for id in parts {
        let weights = evaluator.weights(&doc, id).unwrap();
        for (slot, bone) in found.iter_mut().zip([left, right]) {
            let index = rig(&doc, root).index(bone).unwrap() as u16;
            *slot = (0..weights.0.len()).map(|v| weights.share(v, index)).fold(*slot, f32::max);
        }
    }
    assert!(found.iter().all(|f| *f > 0.9) && are_valid(&doc), "{found:?}");
}

#[test]
fn painting_changes_how_the_model_bends() {
    let (mut doc, root) = person();
    let head = bone(&doc, root, "head");
    doc.edit_rig(root, |r| r.set_turn(head, Quat::from_rotation_z(0.8), false)).unwrap();
    let at = face(&doc, root);
    let top = |doc: &Document| Evaluator::default().scene(doc);
    let before = top(&doc);
    let parts = paint(&mut doc, root, &stroke(WeightTool::Subtract, head), at);
    let after = top(&doc);
    let is_changed = |id: ObjectId| {
        let find = |scene: &[polyonga_core::Instance]| scene.iter().find(|i| i.id == id).unwrap().mesh.clone();
        find(&before).mesh != find(&after).mesh
    };
    assert!(is_changed(parts[0]));
}

#[test]
fn weights_follow_a_shape_that_gets_other_faces() {
    let (mut doc, root) = person();
    let hand = bone(&doc, root, "left_hand");
    let at = face(&doc, root);
    let id = paint(&mut doc, root, &stroke(WeightTool::Add, hand), at)[0];
    let count = weights(&doc, id).0.len();
    let object = doc.get_mut(id).unwrap();
    object.modifiers.push(ObjectModifier::Geometry(Modifier::Subdivide { levels: 1, smooth: false, crease: 0.0 }));
    let finer = weights(&doc, id);
    assert!(finer.0.len() > count && share(&doc, root, id, "left_hand") > 0.8 && are_valid(&doc));
}

#[test]
fn a_removed_bone_leaves_its_points_to_its_parent() {
    let (mut doc, root) = person();
    let hand = bone(&doc, root, "left_hand");
    let at = face(&doc, root);
    let id = paint(&mut doc, root, &stroke(WeightTool::Add, hand), at)[0];
    let before = share(&doc, root, id, "left_hand");
    doc.edit_rig(root, |r| r.remove_bone(hand, true)).unwrap();
    assert!((share(&doc, root, id, "left_lower_arm") - before).abs() < 1e-5 && are_valid(&doc));
    // The number of a bone can be used again, but its points stay where they are.
    let foot = bone(&doc, root, "left_foot");
    doc.follow(&[id], Some(foot)).unwrap();
    doc.edit_rig(root, |r| r.remove_bone(foot, false)).unwrap();
    assert_eq!(doc.get(id).unwrap().follows, None);
}

#[test]
fn one_bone_painted_weights_and_automatic_replace_each_other() {
    let (mut doc, root) = person();
    let (head, hand) = (bone(&doc, root, "head"), bone(&doc, root, "left_hand"));
    let at = face(&doc, root);
    let id = paint(&mut doc, root, &stroke(WeightTool::Add, hand), at)[0];
    doc.follow(&[id], Some(head)).unwrap();
    assert!(doc.get(id).unwrap().weights.is_none());
    // Painting goes on from what the part does now.
    paint(&mut doc, root, &stroke(WeightTool::Add, hand), at);
    assert!(doc.get(id).unwrap().follows.is_none() && doc.get(id).unwrap().weights.is_some());
    let (weights, head) = (weights(&doc, id), rig(&doc, root).index(head).unwrap() as u16);
    assert!((0..weights.0.len()).any(|v| weights.share(v, head) == 1.0));
    // A new skeleton begins without them.
    doc.add_rig(&[root], Template::Person, "Rig", &mut Evaluator::default()).unwrap();
    assert!(doc.objects().iter().all(|o| o.weights.is_none()));
}

#[test]
fn locked_and_hidden_parts_are_not_painted() {
    let (mut doc, root) = person();
    let mut evaluator = Evaluator::default();
    let ids: Vec<_> = RigPainter::new(&doc, root, &mut evaluator).unwrap().parts().collect();
    doc.get_mut(ids[0]).unwrap().locked = true;
    doc.get_mut(ids[1]).unwrap().visible = false;
    let painter = RigPainter::new(&doc, root, &mut evaluator).unwrap();
    assert_eq!(painter.parts().collect::<Vec<_>>(), ids[2..]);
}

#[test]
fn damaged_weights_are_refused() {
    let (mut doc, root) = person();
    let hand = bone(&doc, root, "left_hand");
    let at = face(&doc, root);
    let id = paint(&mut doc, root, &stroke(WeightTool::Add, hand), at)[0];
    let all = project::to_json(&doc).unwrap();
    let own = serde_json::to_string(doc.get(id).unwrap().weights.as_ref().unwrap()).unwrap();
    let text = own.trim_matches('"');
    assert!(all.contains(text));
    for broken in [&text[..text.len() / 2], "AAAA", "?"] {
        assert!(project::from_json(&all.replace(text, broken)).is_err());
    }
}

#[test]
fn strokes_are_undone_even_from_the_disk() {
    let (mut doc, root) = person();
    let bones = ["left_hand", "right_hand"].map(|name| bone(&doc, root, name));
    let mut history = History::with_budget(2_000);
    let mut steps = Vec::new();
    for i in 0..6 {
        steps.push(doc.clone());
        history.push(Snapshot { doc: doc.clone(), revision: i });
        let at = face(&doc, root);
        paint(&mut doc, root, &stroke(WeightTool::Add, bones[i as usize % 2]), at);
    }
    assert!(history.on_disk() > 0);
    for step in steps.iter().rev() {
        assert_eq!(project::to_json(&history.pop().unwrap().doc).unwrap(), project::to_json(step).unwrap());
    }
}

fn turns(rig: &Rig) -> Vec<Quat> {
    rig.bones().iter().map(|b| b.turn).collect()
}

#[test]
fn poses_are_saved_applied_and_mirrored() {
    let (doc, root) = person();
    let mut session = Session::default();
    session.open(doc, None);
    let id = |name: &str| bone(session.doc(), root, name);
    let (left, right, hips) = (id("left_upper_arm"), id("right_upper_arm"), id("hips"));
    let turn = Quat::from_euler(glam::EulerRot::XYZ, 0.3, 0.2, 0.9);
    let save = |rig: &mut Rig| {
        rig.set_turn(left, turn, false)?;
        rig.shift(hips, vec3(0.1, -0.2, 0.3))?;
        rig.save_pose(" Wave ")
    };
    session.edit(|doc| doc.edit_rig(root, save)).unwrap();
    assert_eq!(version(session.doc()), 5);
    let posed = turns(rig(session.doc(), root));
    session
        .edit(|doc| {
            doc.edit_rig(root, |r| {
                r.reset_pose(None);
                Ok(())
            })
        })
        .unwrap();
    session.edit(|doc| doc.edit_rig(root, |r| r.apply_pose("Wave", false))).unwrap();
    assert_eq!(turns(rig(session.doc(), root)), posed);
    // In a mirror the right arm waves, and the model leans to the other side.
    session.edit(|doc| doc.edit_rig(root, |r| r.apply_pose("Wave", true))).unwrap();
    let now = rig(session.doc(), root);
    assert_eq!(now.get(left).unwrap().turn, Quat::IDENTITY);
    assert_eq!(now.get(hips).unwrap().shift, vec3(-0.1, -0.2, 0.3));
    let ends = |rig: &Rig, id: BoneId| rig.posed(Vec3::ONE)[rig.index(id).unwrap()].tail;
    let there = ends(now, right);
    session.undo();
    let here = ends(rig(session.doc(), root), left);
    let middle = rig(session.doc(), root).find("spine").unwrap().head.x;
    assert!((there.x + here.x - 2.0 * middle).abs() < 0.01 && (there.y - here.y).abs() < 0.01, "{here} {there}");
}

#[test]
fn the_list_of_poses_stays_in_order() {
    let (mut doc, root) = person();
    let old = project::to_json(&doc).unwrap();
    let hand = bone(&doc, root, "left_hand");
    let edit = |doc: &mut Document, change: &dyn Fn(&mut Rig) -> Result<(), String>| doc.edit_rig(root, change);
    edit(&mut doc, &|r| r.save_pose("A")).unwrap();
    edit(&mut doc, &|r| r.set_turn(hand, Quat::from_rotation_x(1.0), false)).unwrap();
    edit(&mut doc, &|r| r.save_pose("B")).unwrap();
    edit(&mut doc, &|r| r.save_pose("A")).unwrap();
    let names = |doc: &Document| rig(doc, root).poses().iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&doc), ["A", "B"], "the same name is replaced");
    assert!(edit(&mut doc, &|r| r.rename_pose("A", "B")).unwrap_err().contains("already"));
    assert!(edit(&mut doc, &|r| r.save_pose("  ")).is_err());
    assert!(edit(&mut doc, &|r| r.apply_pose("C", false)).unwrap_err().contains("does not exist"));
    edit(&mut doc, &|r| r.rename_pose("A", "C")).unwrap();
    // They outlive another fit and bones that go away.
    doc.add_rig(&[root], Template::Person, "Rig", &mut Evaluator::default()).unwrap();
    edit(&mut doc, &|r| r.apply_pose("C", false)).unwrap();
    assert!(rig(&doc, root).find("left_hand").unwrap().turn != Quat::IDENTITY);
    edit(&mut doc, &|r| r.remove_bone(hand, false)).unwrap();
    assert!(project::from_json(&project::to_json(&doc).unwrap()).is_ok());
    edit(&mut doc, &|r| r.apply_pose("B", false)).unwrap();
    assert!(!rig(&doc, root).is_posed());
    edit(&mut doc, &|r| r.delete_pose("B")).unwrap();
    edit(&mut doc, &|r| r.delete_pose("C")).unwrap();
    assert!(names(&doc).is_empty() && version(&doc) == 4 && !old.contains("poses"));
}

#[test]
fn a_single_shape_can_be_painted_too() {
    let mut doc = Document::default();
    let shape = Shape::all().into_iter().find(|s| s.kind() == "capsule").unwrap();
    let id = doc.add(polyonga_core::Object::new("Body", Some(shape))).unwrap();
    doc.add_rig(&[id], Template::Chain(3), "Rig", &mut Evaluator::default()).unwrap();
    let last = rig(&doc, id).bones()[2].id;
    let parts = paint(&mut doc, id, &stroke(WeightTool::Add, last), Vec3::ZERO);
    assert_eq!(parts, [id]);
    assert!(are_valid(&doc));
}
