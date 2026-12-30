//! Skeletons in projects: fitting, editing, posing and saving.

use glam::{Quat, Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::library::Library;
use polyonga_core::rig::End;
use polyonga_core::{Document, Evaluator, Lang, Object, ObjectId, Rig, Session, project};

fn character(id: &str) -> (Document, ObjectId) {
    let library = Library::load_from("does-not-exist".into());
    let kit = library.kits.iter().find(|k| k.id == "characters").unwrap();
    let part = kit.parts.iter().find(|p| p.id == id).unwrap();
    let mut doc = Document::default();
    let root = doc.add_part(part, Vec3::ZERO, Lang::En).unwrap();
    (doc, root)
}

fn rigged(id: &str, template: Template) -> (Document, ObjectId) {
    let (mut doc, root) = character(id);
    assert_eq!(doc.add_rig(&[root], template, "Rig", &mut Evaluator::default()).unwrap(), root);
    (doc, root)
}

fn rig(doc: &Document, root: ObjectId) -> &Rig {
    doc.rig_of(root).unwrap().1
}

fn turn(doc: &mut Document, root: ObjectId, bone: &str, turn: Quat) {
    let id = rig(doc, root).find(bone).unwrap().id;
    doc.edit_rig(root, |r| r.set_turn(id, turn, false)).unwrap();
}

/// Everything that is shown, as points in the world.
fn points(doc: &Document) -> Vec<Vec3> {
    let scene = Evaluator::default().scene(doc);
    let world = |i: &polyonga_core::Instance| {
        i.mesh.mesh.positions.iter().map(|p| i.world.transform_point3(*p)).collect::<Vec<_>>()
    };
    scene.iter().filter(|i| !i.is_operand).flat_map(world).collect()
}

#[test]
fn a_person_gets_all_bones_in_the_right_places() {
    for id in ["person", "robot"] {
        let (doc, root) = rigged(id, Template::Person);
        let rig = rig(&doc, root);
        let bounds = Evaluator::default().bounds(&doc, &[root]);
        let size = bounds.size().y;
        let at = |name: &str| rig.find(name).unwrap_or_else(|| panic!("{id} has no {name}")).clone();
        assert_eq!(rig.bones().len(), 19);
        assert!(at("left_hand").tail.x > size * 0.15 && at("right_hand").tail.x < -size * 0.15);
        assert!(at("left_foot").tail.y < size * 0.1 && at("head").tail.y > size * 0.9);
        assert!((0.55..0.95).contains(&(at("head").head.y / size)), "{id} neck {}", at("head").head.y / size);
        assert!((0.2..0.6).contains(&(at("left_upper_leg").head.y / size)));
        for bone in rig.bones() {
            assert!(bone.head.distance(bone.tail) > size * 0.01, "{id} {}", bone.name);
            assert!(bounds.min.cmple(bone.head + 0.02).all() && bounds.max.cmpge(bone.head - 0.02).all());
        }
    }
}

#[test]
fn an_animal_and_a_chain_fit_too() {
    let (doc, root) = rigged("cat", Template::Animal);
    let cat = rig(&doc, root);
    let at = |name: &str| cat.find(name).unwrap_or_else(|| panic!("no {name}")).clone();
    assert!(at("head").tail.z > at("chest").tail.z && at("tail_1").tail.z < at("hips").head.z);
    assert!(at("left_front_foot").head.z > at("left_hind_foot").head.z);
    assert!(at("left_front_foot").head.y < at("left_front_upper_leg").head.y);
    let (doc, root) = rigged("slime", Template::Chain(4));
    let chain = rig(&doc, root).bones();
    assert_eq!(chain.len(), 4);
    assert!(chain.windows(2).all(|b| b[0].tail == b[1].head && b[1].parent == Some(b[0].id)));
}

#[test]
fn posing_moves_only_what_hangs_on_the_bone() {
    let (mut doc, root) = rigged("person", Template::Person);
    let before = points(&doc);
    turn(&mut doc, root, "left_upper_arm", Quat::from_rotation_z(0.8));
    let after = points(&doc);
    let moved: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a.distance(**b) > 1e-3).collect();
    assert!(!moved.is_empty() && moved.iter().all(|(a, _)| a.x > 0.1), "only the left arm moves");
    doc.edit_rig(root, |r| {
        r.reset_pose(None);
        Ok(())
    })
    .unwrap();
    assert_eq!(points(&doc), before);
}

#[test]
fn hands_and_feet_arrive_at_their_targets() {
    let (mut doc, root) = rigged("person", Template::Person);
    let unit = doc.rig_space(root).unit;
    for (name, target) in [("left_lower_arm", vec3(0.3, 1.1, 0.25)), ("right_lower_leg", vec3(-0.15, 0.3, 0.2))] {
        let id = rig(&doc, root).find(name).unwrap().id;
        let tip = |doc: &Document| rig(doc, root).posed(unit)[rig(doc, root).index(id).unwrap()].tail;
        doc.edit_rig(root, |r| r.pull(id, target, unit, None, false)).unwrap();
        assert!(tip(&doc).distance(target) < 1e-3, "{name}: {} is not {target}", tip(&doc));
        doc.edit_rig(root, |r| r.pull(id, target * 20.0, unit, None, false)).unwrap();
        let bones = rig(&doc, root).posed(unit);
        let low = rig(&doc, root).index(id).unwrap();
        let up = rig(&doc, root).index(rig(&doc, root).bones()[low].parent.unwrap()).unwrap();
        let way = |s: polyonga_core::geometry::rig::Segment| (s.tail - s.head).normalize();
        assert!(way(bones[up]).dot(way(bones[low])) > 0.999, "{name} is stretched");
        assert!(way(bones[up]).dot((target * 20.0 - bones[up].head).normalize()) > 0.999);
    }
}

#[test]
fn a_pose_can_be_mirrored_while_turning() {
    let (mut doc, root) = rigged("person", Template::Person);
    let id = rig(&doc, root).find("left_upper_arm").unwrap().id;
    doc.edit_rig(root, |r| r.rotate(id, Quat::from_euler(glam::EulerRot::YXZ, 0.3, 0.5, 0.7), true)).unwrap();
    let unit = doc.rig_space(root).unit;
    let rig = rig(&doc, root);
    let tail = |name: &str| rig.posed(unit)[rig.index(rig.find(name).unwrap().id).unwrap()].tail;
    let (left, right) = (tail("left_lower_arm"), tail("right_lower_arm"));
    assert!((left * vec3(-1.0, 1.0, 1.0)).distance(right) < 1e-3, "{left} {right}");
}

#[test]
fn joints_move_together_and_on_both_sides() {
    let (mut doc, root) = rigged("person", Template::Person);
    let elbow = rig(&doc, root).find("left_upper_arm").unwrap().clone();
    let to = elbow.tail + vec3(0.05, 0.02, 0.0);
    doc.edit_rig(root, |r| r.move_joint(elbow.id, End::Tail, to, true)).unwrap();
    let rig = rig(&doc, root);
    assert_eq!(rig.find("left_lower_arm").unwrap().head, to);
    let other = rig.find("right_lower_arm").unwrap().head;
    assert!(other.distance(to * vec3(-1.0, 1.0, 1.0)) < 1e-5);
    // The middle stays in the middle.
    let neck = rig.find("neck").unwrap().clone();
    doc.edit_rig(root, |r| r.move_joint(neck.id, End::Head, neck.head + Vec3::splat(0.03), true)).unwrap();
    let neck = doc.rig_of(root).unwrap().1.find("neck").unwrap();
    assert!(neck.head.x.abs() < 1e-5 && neck.head.y > 1.0);
}

#[test]
fn bones_can_be_added_removed_and_mirrored() {
    let (mut doc, root) = rigged("person", Template::Person);
    let hand = rig(&doc, root).find("left_hand").unwrap().id;
    let finger = doc.edit_rig(root, |r| r.add_bone(hand, true)).unwrap();
    assert_eq!(rig(&doc, root).bones().len(), 21);
    assert_eq!(rig(&doc, root).get(finger).unwrap().name, "left_bone");
    assert_eq!(rig(&doc, root).twin(finger).unwrap().parent, rig(&doc, root).twin(hand).map(|b| b.id));
    doc.edit_rig(root, |r| r.rename_bone(finger, "left_thumb")).unwrap();
    doc.edit_rig(root, |r| r.mirror_side(finger)).unwrap();
    assert!(rig(&doc, root).find("right_thumb").is_some());
    let spine = rig(&doc, root).find("spine").unwrap().clone();
    doc.edit_rig(root, |r| r.remove_bone(spine.id, true)).unwrap();
    assert_eq!(rig(&doc, root).find("chest").unwrap().parent, spine.parent);
    assert!(doc.edit_rig(root, |r| r.rename_bone(finger, "hips")).is_err());
    assert!(doc.edit_rig(root, |r| r.remove_bone(999, true)).is_err());
}

#[test]
fn a_part_can_follow_one_bone() {
    let (mut doc, root) = rigged("person", Template::Person);
    let part = doc.objects().iter().find(|o| o.name.to_lowercase().contains("torso")).unwrap().id;
    let head = rig(&doc, root).find("head").unwrap().id;
    doc.follow(&[part], Some(head)).unwrap();
    let mut evaluator = Evaluator::default();
    let weights = evaluator.weights(&doc, part).unwrap();
    let place = rig(&doc, root).index(head).unwrap() as u16;
    assert!(weights.0.iter().all(|b| b[0] == (place, 1.0)));
    // Without its bone, the part finds other ones again.
    doc.edit_rig(root, |r| r.remove_bone(head, true)).unwrap();
    assert!(evaluator.weights(&doc, part).unwrap().0.iter().any(|b| b[0].1 < 1.0));
    doc.reparent(part, None).unwrap();
    assert!(doc.get(part).unwrap().follows.is_none() && doc.rig_of(part).is_none());
    assert!(doc.follow(&[part], None).is_err());
}

#[test]
fn skeletons_are_saved_copied_and_undone() {
    let (doc, root) = rigged("person", Template::Person);
    let mut session = Session::default();
    session.open(doc, None);
    let id = rig(session.doc(), root).find("head").unwrap().id;
    let rest = points(session.doc());
    session.edit(|doc| doc.edit_rig(root, |r| r.set_turn(id, Quat::from_rotation_y(0.5), false))).unwrap();
    let posed = points(session.doc());
    assert_ne!(rest, posed);
    let text = project::to_json(session.doc()).unwrap();
    assert!(text.contains("\"version\": 4") || text.contains("\"version\":4"));
    let back = project::from_json(&text).unwrap();
    assert_eq!(points(&back), posed);
    let copy = session.edit(|doc| doc.duplicate(&[root])).unwrap()[0];
    assert_eq!(rig(session.doc(), copy), rig(session.doc(), root));
    session.undo();
    session.undo();
    assert_eq!(points(session.doc()), rest);
}

#[test]
fn projects_without_bones_keep_their_version() {
    let (mut doc, root) = character("person");
    let version = |doc: &Document| {
        let value: serde_json::Value = serde_json::from_str(&project::to_json(doc).unwrap()).unwrap();
        value["version"].as_u64().unwrap()
    };
    let before = project::to_json(&doc).unwrap();
    assert_eq!(version(&doc), 2);
    doc.add_rig(&[root], Template::Person, "Rig", &mut Evaluator::default()).unwrap();
    assert_eq!(version(&doc), 4);
    doc.remove_rig(root).unwrap();
    assert_eq!(project::to_json(&doc).unwrap(), before);
}

#[test]
fn damaged_skeletons_are_refused() {
    let (doc, _) = rigged("person", Template::Person);
    let text = project::to_json(&doc).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    fn bones(value: &mut serde_json::Value) -> Option<&mut serde_json::Value> {
        if value.get("rig").is_some() {
            return value.get_mut("rig")?.get_mut("bones");
        }
        match value {
            serde_json::Value::Array(all) => all.iter_mut().find_map(bones),
            serde_json::Value::Object(all) => all.values_mut().find_map(bones),
            _ => None,
        }
    }
    let list = bones(&mut value).unwrap();
    list[1]["parent"] = 7.into();
    assert!(project::from_json(&value.to_string()).unwrap_err().contains("damaged"));
}

#[test]
fn several_objects_become_one_group() {
    let mut doc = Document::default();
    let shape = Shape::all().into_iter().find(|s| s.kind() == "box");
    let mut ids = Vec::new();
    for i in 0..3 {
        let mut object = Object::new("box", shape.clone());
        object.transform.position = Vec3::Y * i as f32;
        ids.push(doc.add(object).unwrap());
    }
    let mut evaluator = Evaluator::default();
    let root = doc.add_rig(&ids, Template::Chain(3), "Arm", &mut evaluator).unwrap();
    assert_eq!(doc.children(Some(root)).count(), 3);
    assert_eq!(rig(&doc, root).bones().len(), 3);
    // Again on a part of it: the same skeleton is replaced.
    assert_eq!(doc.add_rig(&ids[..1], Template::Chain(5), "Arm", &mut evaluator).unwrap(), root);
    assert_eq!(rig(&doc, root).bones().len(), 5);
    assert!(Document::default().add_rig(&[], Template::Person, "x", &mut evaluator).is_err());
}

#[test]
fn stretched_groups_turn_without_shearing() {
    let (mut doc, root) = character("robot");
    doc.get_mut(root).unwrap().transform.scale = vec3(1.0, 2.0, 1.0);
    doc.add_rig(&[root], Template::Person, "Rig", &mut Evaluator::default()).unwrap();
    let unit = doc.rig_space(root).unit;
    let lengths = |doc: &Document| rig(doc, root).posed(unit).iter().map(|s| s.length()).collect::<Vec<_>>();
    let before = lengths(&doc);
    turn(&mut doc, root, "left_upper_arm", Quat::from_rotation_z(1.2));
    for (a, b) in before.iter().zip(lengths(&doc)) {
        assert!((a - b).abs() < 1e-3);
    }
}
