//! Shape keys in GLB files: written, checked like other programs do and read again.

mod common;

use common::models::{compare, file, shown};
use common::{File, index};
use glam::{Quat, Vec3, vec3};
use polyonga_core::clip::{Clip, Key};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{Axis, Mesh, Modifier, Shape};
use polyonga_core::object::ObjectModifier;
use polyonga_core::{Document, Easing, Evaluator, Object, ObjectId, Stance, Transform};
use polyonga_export::{Engine, Imported, Options, Selection, export, glb, glb_import};
use serde_json::Value;
use std::sync::Arc;

/// Adds a key that moves every point by what `way` tells for its place.
fn key(doc: &mut Document, id: ObjectId, name: &str, value: f32, way: impl Fn(Vec3) -> Vec3) {
    let moves = mesh(doc, id).positions.iter().map(|&p| way(p)).collect();
    doc.insert_morph(id, name, moves).unwrap();
    doc.set_morph(id, name, value).unwrap();
}

fn mesh(doc: &Document, id: ObjectId) -> Mesh {
    match &doc.get(id).unwrap().shape {
        Some(Shape::Mesh(mesh)) => Mesh::clone(mesh),
        other => panic!("not a mesh: {other:?}"),
    }
}

fn add(doc: &mut Document, name: &str, shape: Shape) -> ObjectId {
    let id = doc.add(Object::new(name, Some(Shape::Mesh(shape.build().into())))).unwrap();
    let red = doc.palette.find("red").unwrap();
    doc.get_mut(id).unwrap().colors = vec![red];
    id
}

/// A box of two meters whose upper half gets taller, and whose right side gets wider at the top.
fn head(doc: &mut Document, name: &str) -> ObjectId {
    let id = add(doc, name, Shape::Box(BoxShape { size: Vec3::splat(2.0) }));
    key(doc, id, "tall", 0.25, |p| if p.y > 1.0 { Vec3::Y } else { Vec3::ZERO });
    key(doc, id, "side", -0.5, |p| if p.y > 1.0 && p.x > 0.0 { vec3(0.5, 0.0, 0.0) } else { Vec3::ZERO });
    id
}

fn again(doc: &Document, options: Options) -> Imported {
    let bytes = glb::encode(doc, &Selection::new(doc, None).unwrap(), options).unwrap();
    check(&File::new(&bytes));
    let copy = glb_import::read(&bytes, "copy").unwrap();
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    copy
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], |a| a)
}

fn vector(value: &Value) -> Vec3 {
    Vec3::from_slice(&array(value).iter().map(|v| v.as_f64().unwrap() as f32).collect::<Vec<_>>())
}

/// What the rules for these files demand of shape keys.
fn check(file: &File) {
    let accessor = |value: &Value| &file.list("accessors")[index(value)];
    for mesh in file.list("meshes") {
        let names = array(&mesh["extras"]["targetNames"]);
        assert_eq!(names.len(), array(&mesh["weights"]).len());
        for primitive in array(&mesh["primitives"]) {
            let count = &accessor(&primitive["attributes"]["POSITION"])["count"];
            assert_eq!(array(&primitive["targets"]).len(), names.len());
            for list in array(&primitive["targets"]).iter().flat_map(|t| [&t["POSITION"], &t["NORMAL"]]) {
                let (ways, accessor) = (file.vectors(list), accessor(list));
                assert_eq!((&accessor["count"], &accessor["type"]), (count, &"VEC3".into()));
                assert_eq!(ways.len(), index(count));
                let low = ways.iter().copied().reduce(Vec3::min).unwrap();
                let high = ways.iter().copied().reduce(Vec3::max).unwrap();
                assert_eq!((vector(&accessor["min"]), vector(&accessor["max"])), (low, high));
            }
        }
    }
    for animation in file.list("animations") {
        assert!(!array(&animation["channels"]).is_empty());
        for channel in array(&animation["channels"]).iter().filter(|c| c["target"]["path"] == "weights") {
            let sampler = &animation["samplers"][index(&channel["sampler"])];
            let mesh = &file.list("nodes")[index(&channel["target"]["node"])]["mesh"];
            let keys = array(&file.list("meshes")[index(mesh)]["weights"]).len();
            let count = |list: &str| index(&accessor(&sampler[list])["count"]);
            assert_eq!(count("output"), count("input") * keys);
        }
    }
}

/// Every point of the copy has to be moved like the one at the same place.
fn same_keys(old: &Object, new: &Object, points: [&Mesh; 2]) {
    let of = |o: &Object| o.morphs().iter().map(|k| (k.name.clone(), k.value)).collect::<Vec<_>>();
    assert_eq!(of(old), of(new));
    assert_eq!(points[0].positions.len(), points[1].positions.len());
    for (old, new) in old.morphs().iter().zip(new.morphs()) {
        for (p, way) in points[1].positions.iter().zip(new.moves.iter()) {
            let here = points[0].positions.iter().zip(old.moves.iter()).filter(|(q, _)| q.distance(*p) < 1e-5);
            assert!(here.into_iter().any(|(_, w)| w.distance(*way) < 1e-5), "{}: {p} {way}", new.name);
        }
    }
}

#[test]
fn names_values_and_moves_come_back() {
    let mut doc = Document::default();
    let id = head(&mut doc, "head");
    key(&mut doc, id, "nothing", 1.0, |_| Vec3::ZERO);
    // Two materials, one of which the keys hardly touch.
    let blue = doc.palette.find("blue").unwrap();
    let object = doc.get_mut(id).unwrap();
    object.colors.push(blue);
    if let Some(Shape::Mesh(mesh)) = &mut object.shape {
        let mut plain = Mesh::clone(mesh);
        let low = (0..plain.faces.len()).find(|&f| plain.face_normal(f).y < -0.9).unwrap();
        plain.faces[low].slot = 1;
        *mesh = plain.into();
    }
    let written = file(&doc, Options::default());
    let mesh_part = &written.list("meshes")[0];
    assert_eq!(mesh_part["extras"]["targetNames"], serde_json::json!(["tall", "side", "nothing"]));
    assert_eq!(array(&mesh_part["primitives"]).len(), 2);
    compare(&written, None, &shown(&doc, Stance::Rest), 1e-5);

    let copy = again(&doc, Options::default()).doc;
    let new = &copy.objects()[0];
    same_keys(doc.get(id).unwrap(), new, [&mesh(&doc, id), &mesh(&copy, new.id)]);
    assert_eq!(mesh(&copy, new.id).faces.len(), 6);
    assert!(new.rig.is_none());
}

#[test]
fn modifiers_smooth_shading_and_mirrored_objects() {
    for scale in [Vec3::ONE, vec3(-1.5, 1.0, 0.5)] {
        for smooth in [0.0, 60.0] {
            let mut doc = Document::default();
            let id = head(&mut doc, "head");
            doc.set_morph(id, "tall", 1.0).unwrap();
            let object = doc.get_mut(id).unwrap();
            object.smooth = smooth;
            object.transform = Transform { position: Vec3::X, rotation: vec3(20.0, 30.0, 0.0), scale };
            let modifiers = [
                Modifier::Mirror { axis: Axis::X, offset: 3.0 },
                Modifier::Subdivide { levels: 2, smooth: true, crease: 0.0 },
            ];
            object.modifiers = modifiers.map(ObjectModifier::Geometry).to_vec();
            compare(&file(&doc, Options::default()), None, &shown(&doc, Stance::Rest), 1e-4);
            let copy = again(&doc, Options::default()).doc;
            compare(&file(&copy, Options::default()), None, &shown(&doc, Stance::Rest), 1e-4);
            assert!(copy.objects()[0].smooth >= smooth.min(1.0));
        }
    }
}

#[test]
fn merged_models_share_their_keys() {
    let mut doc = Document::default();
    let one = head(&mut doc, "one");
    let other = head(&mut doc, "other");
    let place = Transform { position: Vec3::X * 5.0, rotation: vec3(0.0, 40.0, 10.0), scale: vec3(-1.0, 2.0, 1.0) };
    doc.set_transform(other, place).unwrap();
    doc.delete_morph(one, "tall").unwrap();
    key(&mut doc, other, "deep", 0.75, |p| Vec3::Z * p.z);
    let stone = add(&mut doc, "stone", Shape::Box(BoxShape { size: Vec3::ONE }));
    doc.set_transform(stone, Transform::at(Vec3::X * -4.0)).unwrap();
    for options in [Options { merge: true, ..Options::default() }, Options::preset(Engine::Godot)] {
        let written = file(&doc, Options { collision: Default::default(), pivot: Default::default(), ..options });
        check(&written);
        assert_eq!(written.list("meshes").len(), 1);
        assert_eq!(written.list("meshes")[0]["extras"]["targetNames"], serde_json::json!(["side", "tall", "deep"]));
        compare(&written, None, &shown(&doc, Stance::Rest), 1e-4);
    }
}

/// Two parts with a skeleton. One clip moves bones and keys, and the other only bones.
fn talking() -> (Document, ObjectId) {
    let mut doc = Document::default();
    let (head, teeth) = (head(&mut doc, "head"), head(&mut doc, "teeth"));
    doc.delete_morph(teeth, "side").unwrap();
    doc.set_morph(teeth, "tall", 0.0).unwrap();
    doc.set_transform(teeth, Transform::at(vec3(0.5, 2.0, 1.0))).unwrap();
    let root = doc.add_rig(&[head, teeth], Template::Chain(2), "model", &mut Evaluator::default()).unwrap();
    doc.set_transform(root, Transform { rotation: vec3(0.0, 50.0, 0.0), ..Transform::at(Vec3::ONE) }).unwrap();
    doc.edit_rig(root, |rig| {
        let bone = rig.bones()[1].id;
        for name in ["talk", "nod"] {
            rig.add_clip(name)?;
            let turn = |frame, angle| Key { frame, turn: Quat::from_rotation_x(angle), shift: Vec3::ZERO, ..REST };
            rig.edit_clip(name, |clip| {
                clip.put(bone, turn(0, 0.0));
                clip.put(bone, turn(12, 0.6));
                Ok(())
            })?;
        }
        for (frame, value) in [(0, 0.1), (7, 1.0), (20, 0.4)] {
            rig.key_shape("talk", frame, "tall", value)?;
        }
        Ok(())
    })
    .unwrap();
    (doc, root)
}

const REST: Key = Key { frame: 0, turn: Quat::IDENTITY, shift: Vec3::ZERO, easing: Easing::Smooth };

#[test]
fn clips_move_bones_and_keys() {
    let (doc, root) = talking();
    let rig = doc.rig_of(root).unwrap().1;
    for options in [Options::default(), Options { merge: true, ..Options::default() }] {
        let written = file(&doc, options);
        check(&written);
        for clip in rig.clips() {
            for frame in [0.0, 3.0, 7.0, 11.0, 20.0, 29.0, 30.0] {
                let pose = Stance::As(Arc::new(rig.at_frame(clip, frame)));
                compare(&written, Some((&clip.name, frame / 30.0)), &shown(&doc, pose), 2e-3);
            }
            let channels = array(&written.animation(&clip.name)["channels"]);
            let weights = channels.iter().filter(|c| c["target"]["path"] == "weights").count();
            assert_eq!(weights, if options.merge { 1 } else { 2 }, "{}", clip.name);
        }
    }

    let copy = again(&doc, Options::default()).doc;
    let model = copy.objects().iter().find(|o| o.rig.is_some()).unwrap();
    let new = model.rig.as_ref().unwrap();
    assert_eq!(new.shapes().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["tall"]);
    assert!(new.clip("nod").unwrap().track(new.shapes()[0].id).is_none());
    let names: Vec<_> = copy.objects().iter().flat_map(|o| o.morphs()).map(|k| (k.name.as_str(), k.value)).collect();
    assert_eq!(names, [("tall", 0.25), ("side", -0.5), ("tall", 0.0)]);
    let (from, to) = (file(&doc, Options::default()), file(&copy, Options::default()));
    for clip in rig.clips() {
        for part in [0.0, 0.13, 0.4, 0.77, 1.0] {
            let moment = Some((clip.name.as_str(), part));
            let wanted: Vec<_> = from.triangles(moment).into_iter().map(|t| t.0).collect();
            compare(&to, moment, &wanted, 2e-3);
        }
    }
}

#[test]
fn held_keys_jump_and_need_no_bones() {
    let mut doc = Document::default();
    let id = head(&mut doc, "head");
    doc.add_rig(&[id], Template::Chain(1), "model", &mut Evaluator::default()).unwrap();
    doc.edit_rig(id, |rig| {
        rig.add_clip("blink")?;
        rig.edit_clip("blink", |clip| {
            (clip.length, clip.loops) = (20, false);
            Ok(())
        })?;
        rig.add_shape_track("blink", "tall", &[(0, 0.0), (8, 1.0), (16, 0.5)])?;
        let track = rig.find_shape("tall").unwrap().id;
        rig.edit_clip("blink", |clip| {
            clip.ease(&[(track, 0), (track, 8)], Easing::Hold);
            Ok(())
        })
    })
    .unwrap();
    let written = file(&doc, Options::default());
    check(&written);
    for (frame, wanted) in [(0.0, 0.0), (7.9, 0.0), (8.0, 1.0), (15.9, 1.0), (16.0, 0.5), (20.0, 0.5)] {
        let node = written.list("nodes").iter().position(|n| n.get("skin").is_some()).unwrap();
        let values = written.values(node, Some(("blink", frame / 30.0 + 1e-6)));
        assert!((values[0] - wanted).abs() < 1e-3 && values[1] == -0.5, "{frame}: {values:?}");
    }
    let copy = again(&doc, Options::default()).doc;
    let rig = copy.objects()[0].rig.as_ref().unwrap();
    let keys = |clip: &Clip| -> Vec<(u32, f32, bool)> {
        let keys = clip.tracks().iter().flat_map(|t| t.keys());
        keys.map(|k| (k.frame, k.shift.x, k.easing == Easing::Hold)).collect()
    };
    let clip = rig.clip("blink").unwrap();
    assert_eq!(keys(clip), [(0, 0.0, true), (8, 1.0, true), (16, 0.5, false), (20, 0.5, false)]);
    assert!(!clip.loops);
}

#[test]
fn closed_lips_stay_apart() {
    let mut lips = Mesh::default();
    for y in [0.0, -1.0] {
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let verts = corners.map(|(x, up)| lips.push_vertex(vec3(x, y + up, 0.0)));
        lips.push_face(verts, 0);
    }
    let mut doc = Document::default();
    let id = add(&mut doc, "lips", Shape::Mesh(lips.into()));
    // Only the upper edge of the lower lip moves.
    let moves = (0..8).map(|v| if v >= 6 { Vec3::Y * -0.5 } else { Vec3::ZERO }).collect();
    doc.insert_morph(id, "open", moves).unwrap();
    let copy = again(&doc, Options::default()).doc;
    let new = &copy.objects()[0];
    same_keys(doc.get(id).unwrap(), new, [&mesh(&doc, id), &mesh(&copy, new.id)]);
    let moved = new.morphs()[0].moves.iter().filter(|m| **m != Vec3::ZERO).count();
    assert_eq!((moved, mesh(&copy, new.id).faces.len()), (2, 2));
}

#[test]
fn versions_for_far_away_have_the_same_keys() {
    let mut doc = Document::default();
    let id = add(&mut doc, "ball", Shape::Sphere(Default::default()));
    doc.get_mut(id).unwrap().smooth = 60.0;
    let top = mesh(&doc, id).bounds().max.y;
    key(&mut doc, id, "tall", 1.0, |p| Vec3::Y * p.y);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("morphs");
    std::fs::create_dir_all(&dir).unwrap();
    export(&doc, None, &dir.join("ball.glb"), Options { levels: 2, ..Options::default() }).unwrap();
    for name in ["ball", "ball_LOD1", "ball_LOD2"] {
        let file = File::new(&std::fs::read(dir.join(format!("{name}.glb"))).unwrap());
        check(&file);
        assert_eq!(file.list("meshes")[0]["extras"]["targetNames"], serde_json::json!(["tall"]));
        let high = file.triangles(None).into_iter().flat_map(|t| t.0).map(|p| p.y).fold(0.0, f32::max);
        assert!((high - top * 2.0).abs() < top * 0.25, "{name}: {high} instead of {}", top * 2.0);
    }
}
