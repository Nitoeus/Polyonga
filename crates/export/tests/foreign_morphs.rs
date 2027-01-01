//! Shape keys in GLB files like other programs write them, and in broken ones.

mod common;

use common::builder::Builder;
use common::models::shown;
use glam::{Vec3, vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Easing, Evaluator, Object, Rig, Stance};
use polyonga_export::{Imported, glb_import};
use serde_json::{Value, json};
use std::sync::Arc;

fn read(file: &Builder) -> Imported {
    glb_import::read(&file.bytes(), "x").unwrap()
}

/// Gives the shape of the square keys with these ways of its four corners.
fn keys(file: &mut Builder, keys: &[[Vec3; 4]]) {
    let targets: Vec<Value> = keys.iter().map(|ways| json!({ "POSITION": file.points(ways) })).collect();
    file.json["meshes"][0]["primitives"][0]["targets"] = json!(targets);
}

/// Adds an animation of the shape keys of some nodes.
fn animate(file: &mut Builder, way: &str, times: &[f32], nodes: &[(usize, &[f32])]) {
    let input = file.floats("SCALAR", times);
    let (mut samplers, mut channels) = (Vec::new(), Vec::new());
    for (i, (node, values)) in nodes.iter().enumerate() {
        samplers.push(json!({ "input": input, "output": file.floats("SCALAR", values), "interpolation": way }));
        channels.push(json!({ "sampler": i, "target": { "node": node, "path": "weights" } }));
    }
    file.add("animations", json!({ "name": "talk", "samplers": samplers, "channels": channels }));
}

fn png() -> Vec<u8> {
    let mut image = Image::new(2, 2);
    image.rgba = vec![200, 100, 50, 255, 0, 0, 0, 128, 255, 255, 255, 255, 10, 20, 30, 255];
    image.to_png().unwrap()
}

fn names(object: &Object) -> Vec<(&str, f32)> {
    object.morphs().iter().map(|k| (k.name.as_str(), k.value)).collect()
}

fn rig(doc: &Document) -> &Arc<Rig> {
    doc.objects().iter().find_map(|o| o.rig.as_ref()).unwrap()
}

/// Whether a corner is there at a moment of the clip.
fn has_corner(doc: &Document, seconds: f32, wanted: Vec3) -> bool {
    let (rig, clip) = (rig(doc), rig(doc).clip("talk").unwrap());
    let stance = Stance::As(Arc::new(rig.at_frame(clip, seconds * clip.rate as f32)));
    shown(doc, stance).into_iter().flatten().any(|p| p.distance(wanted) < 3e-3)
}

const LIFT: [Vec3; 4] = [Vec3::ZERO, Vec3::ZERO, Vec3::Y, Vec3::Y];

#[test]
fn short_lists_curves_and_keys_without_names() {
    let mut file = Builder::square();
    // Only the last two corners are listed, and without any numbers for the others.
    let places = file.view(&[2, 3]);
    let ways = file.view(&[0.0_f32, 1.0, 0.0, 0.0, 1.0, 0.0].map(f32::to_le_bytes).concat());
    let sparse = json!({ "count": 2, "indices": { "bufferView": places, "componentType": 5121 },
        "values": { "bufferView": ways } });
    let lift = file.add("accessors", json!({ "componentType": 5126, "type": "VEC3", "count": 4, "sparse": sparse }));
    // Small whole numbers that mean parts of one, where a corner is replaced as well.
    let bytes = [[0, 0, 127, 0]; 4].concat();
    let (base, place, other) = (file.view(&bytes), file.view(&[1, 0]), file.view(&[0, 0, 129, 0]));
    file.json["bufferViews"][base]["byteStride"] = json!(4);
    let sparse = json!({ "count": 1, "indices": { "bufferView": place, "componentType": 5123 },
        "values": { "bufferView": other } });
    let deep = file.add(
        "accessors",
        json!({ "bufferView": base, "componentType": 5120, "normalized": true, "type": "VEC3", "count": 4,
            "sparse": sparse }),
    );
    file.json["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": lift }, { "POSITION": deep }]);
    file.json["meshes"][0]["weights"] = json!([0.1, 0.1]);
    file.json["nodes"][0] = json!({ "name": "face", "children": [1, 2], "scale": [2, 2, 2] });
    file.add("nodes", json!({ "name": "skin", "mesh": 0, "weights": [0.0, 0.5], "translation": [1, 0, 0] }));
    file.add("nodes", json!({ "name": "copy", "mesh": 0, "translation": [5, 0, 0] }));
    // Speeds before, values and speeds after, for two keys at every moment.
    let values = [0.0, 0.0, 0.0, 0.5, 2.0, 0.0, 0.0, 0.0, 1.0, 0.5, 0.0, 0.0];
    animate(&mut file, "CUBICSPLINE", &[0.0, 1.0], &[(1, &values)]);

    let model = read(&file);
    assert!(model.notes.is_empty(), "{:?}", model.notes);
    let doc = &model.doc;
    let find = |name: &str| doc.objects().iter().find(|o| o.name == name).unwrap();
    assert_eq!(names(find("skin")), [("key 1", 0.0), ("key 2", 0.5)]);
    assert_eq!(names(find("copy")), [("key 1", 0.1), ("key 2", 0.1)]);
    let moves: Vec<Vec3> = find("skin").morphs()[1].moves.to_vec();
    assert_eq!(moves.iter().filter(|m| **m == Vec3::Z).count(), 3);
    assert_eq!(moves.iter().filter(|m| **m == -Vec3::Z).count(), 1);
    // The second key never changes, and the copy is not part of the clip.
    assert!(find("skin").rig.is_some() && find("face").rig.is_none());
    assert_eq!(rig(doc).bones().len(), 1);
    assert_eq!(rig(doc).shapes().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["key 1"]);
    for (seconds, value) in [(0.0, 0.0), (0.25, 0.4375), (0.5, 0.75), (1.0, 1.0)] {
        assert!(has_corner(doc, seconds, vec3(4.0, 2.0 + value * 2.0, 1.0)), "{seconds}");
    }
    assert!(!rig(doc).clip("talk").unwrap().loops);
}

/// Two nodes with one shape below a group.
fn eyes() -> Builder {
    let mut file = Builder::square();
    keys(&mut file, &[LIFT, [Vec3::X; 4]]);
    file.json["meshes"][0]["extras"] = json!({ "targetNames": ["blink", "blink"] });
    file.json["nodes"][0] = json!({ "name": "eyes", "children": [1, 2] });
    file.add("nodes", json!({ "name": "left", "mesh": 0 }));
    file.add("nodes", json!({ "name": "right", "mesh": 0, "translation": [3, 0, 0] }));
    file
}

#[test]
fn keys_that_do_other_things_get_other_names() {
    let mut file = eyes();
    let (left, right) = ([0.0, 0.0, 1.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    animate(&mut file, "STEP", &[0.0, 0.5, 1.0], &[(1, &left), (2, &right)]);
    let doc = read(&file).doc;
    let find = |name: &str| doc.objects().iter().find(|o| o.name == name).unwrap();
    assert_eq!(names(find("left")), [("blink", 0.0), ("blink 2", 0.0)]);
    assert_eq!(names(find("right")), [("blink 3", 0.0), ("blink 2", 0.0)]);
    assert!(find("eyes").rig.is_some());
    let has = |seconds: f32, x: f32, y: f32| has_corner(&doc, seconds, vec3(x, y, 0.0));
    assert!(has(0.4, 0.0, 1.0) && has(0.6, 0.0, 2.0) && has(0.6, 3.0, 1.0) && !has(0.6, 3.0, 2.0));
    assert!(has(1.0, 0.0, 2.0) && has(1.0, 3.0, 2.0));
    let tracks = rig(&doc).clip("talk").unwrap().tracks();
    assert!(tracks.iter().all(|t| t.keys().iter().any(|k| k.easing == Easing::Hold)));

    // One name is enough for those that always do the same.
    let mut file = eyes();
    animate(&mut file, "LINEAR", &[0.0, 0.5, 1.0], &[(1, &left), (2, &left)]);
    let doc = read(&file).doc;
    assert_eq!(rig(&doc).shapes().len(), 1);
    assert!(doc.objects()[1..].iter().all(|o| names(o) == [("blink", 0.0), ("blink 2", 0.0)]));

    // The right eye stays still, so it must not blink with the left one.
    let mut file = eyes();
    animate(&mut file, "LINEAR", &[0.0, 0.5, 1.0], &[(1, &left)]);
    file.json["nodes"][1]["children"] = json!([2]);
    file.json["nodes"][0]["children"] = json!([1]);
    let doc = read(&file).doc;
    assert!(has_corner(&doc, 1.0, Vec3::Y * 2.0) && !has_corner(&doc, 1.0, vec3(3.0, 2.0, 0.0)));
}

#[test]
fn faces_that_a_key_folds_stay_triangles() {
    for (way, faces) in [(vec3(0.3, 0.2, 0.0), 1), (vec3(0.0, 0.0, 0.5), 2)] {
        let mut file = Builder::square();
        keys(&mut file, &[[Vec3::ZERO, way, Vec3::ZERO, Vec3::ZERO]]);
        let doc = read(&file).doc;
        let Some(Shape::Mesh(mesh)) = &doc.objects()[0].shape else { panic!("no mesh") };
        assert_eq!(mesh.faces.len(), faces, "{way}");
        assert_eq!(doc.objects()[0].morphs()[0].moves.iter().filter(|m| **m == way).count(), 1);
    }
}

#[test]
fn parts_with_other_pictures_keep_their_own_keys() {
    let mut file = Builder::square().picture(&png());
    keys(&mut file, &[LIFT, [Vec3::Z; 4]]);
    let mut other = file.json["meshes"][0]["primitives"][0].clone();
    other.as_object_mut().unwrap().remove("material");
    other["targets"][0] = other["targets"][1].clone();
    // This part has one key less than the other one.
    other["targets"].as_array_mut().unwrap().pop();
    let points = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y].map(|p| p + Vec3::X * 2.0);
    other["attributes"]["POSITION"] = json!(file.points(&points));
    file.json["meshes"][0]["primitives"].as_array_mut().unwrap().push(other);
    file.json["meshes"][0]["weights"] = json!([1.0, 0.25]);
    let doc = read(&file).doc;
    let all: Vec<_> = doc.objects().iter().map(|o| names(o)).collect();
    assert_eq!(all, [vec![("key 1", 1.0), ("key 2", 0.25)], vec![("key 1", 1.0)]]);
}

#[test]
fn too_many_keys_are_left_out() {
    let mut file = Builder::square();
    keys(&mut file, &[LIFT]);
    let target = file.json["meshes"][0]["primitives"][0]["targets"][0].clone();
    file.json["meshes"][0]["primitives"][0]["targets"] = json!(vec![target; 400]);
    animate(&mut file, "LINEAR", &[0.0, 1.0], &[(0, &[vec![0.0; 400], vec![1.0; 400]].concat())]);
    let model = read(&file);
    assert_eq!(model.doc.objects()[0].morphs().len(), polyonga_core::morph::MOST_KEYS);
    assert_eq!(rig(&model.doc).shapes().len(), polyonga_core::morph::MOST_KEYS);
    assert_eq!(model.notes, ["there were too many shape keys, so some were left out"]);

    // A small file that claims to have a lot.
    let mut file = Builder::square();
    let empty = file.add("accessors", json!({ "componentType": 5126, "type": "VEC3", "count": 4 }));
    file.json["meshes"][0]["primitives"][0]["targets"] = json!(vec![json!({ "POSITION": empty }); 300]);
    file.json["nodes"] = (0..4000).map(|_| json!({ "mesh": 0 })).collect();
    file.json["scenes"][0]["nodes"] = (0..4000).collect();
    let start = std::time::Instant::now();
    assert_eq!(read(&file).doc.objects().len(), 4000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// A square with a short list, names and a clip.
fn blinking() -> Builder {
    let mut file = Builder::square();
    let (places, ways) = (file.view(&[2, 3]), file.view(&[0_u8, 0, 128, 63].repeat(6)));
    let sparse = json!({ "count": 2, "indices": { "bufferView": places, "componentType": 5121 },
        "values": { "bufferView": ways } });
    let short = file.add("accessors", json!({ "componentType": 5126, "type": "VEC3", "count": 4, "sparse": sparse }));
    let long = file.points(&LIFT);
    file.json["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": short }, { "POSITION": long }]);
    file.json["meshes"][0]["extras"] = json!({ "targetNames": ["one", "two"] });
    animate(&mut file, "LINEAR", &[0.0, 1.0], &[(0, &[0.0, 1.0, 1.0, 0.0])]);
    file
}

type Change = fn(&mut Value);

#[test]
fn broken_keys_are_refused_or_ignored() {
    let refused: [Change; 9] = [
        |j| j["accessors"][3]["count"] = json!(3),
        |j| j["accessors"][4]["count"] = json!(3),
        |j| j["accessors"][3]["sparse"]["count"] = json!(u64::MAX),
        |j| j["accessors"][3]["sparse"]["indices"]["byteOffset"] = json!(1),
        |j| j["accessors"][3]["sparse"]["values"]["bufferView"] = json!(99),
        |j| j["accessors"][4]["type"] = json!("VEC2"),
        |j| j["meshes"][0]["primitives"][0]["targets"][1]["POSITION"] = json!(99),
        |j| j["accessors"][6]["count"] = json!(3),
        |j| j["animations"][0]["samplers"][0]["output"] = json!(99),
    ];
    for (i, change) in refused.into_iter().enumerate() {
        let mut file = blinking();
        change(&mut file.json);
        let error = glb_import::read(&file.bytes(), "x").unwrap_err();
        assert!(error.contains("damaged"), "{i}: {error}");
    }
    let ignored: [(Change, [&str; 2]); 5] = [
        (|_| {}, ["one", "two"]),
        (|j| j["accessors"][3]["count"] = json!(u64::MAX), ["one", "two"]),
        (|j| j["meshes"][0]["extras"] = json!({ "targetNames": [7, " two "] }), ["key 1", "two"]),
        (|j| j["meshes"][0]["extras"] = json!("nothing"), ["key 1", "key 2"]),
        (|j| j["meshes"][0]["weights"] = json!([1.0]), ["one", "two"]),
    ];
    for (i, (change, wanted)) in ignored.into_iter().enumerate() {
        let mut file = blinking();
        change(&mut file.json);
        let doc = read(&file).doc;
        assert_eq!(names(&doc.objects()[0]).iter().map(|n| n.0).collect::<Vec<_>>(), wanted, "{i}");
    }
}

#[test]
fn damaged_bytes_never_crash() {
    let mut random = 11_u32;
    let mut next = |below: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as usize % below
    };
    let mut good = 0;
    for file in [blinking().bytes(), eyes().bytes()] {
        for _ in 0..3000 {
            let mut bytes = file.clone();
            for _ in 0..=next(3) {
                let at = next(bytes.len());
                bytes[at] = if bytes[at].is_ascii_digit() { b'0' + next(10) as u8 } else { next(256) as u8 };
            }
            if let Ok(mut model) = glb_import::read(&bytes, "x") {
                model.doc.validate().unwrap();
                Evaluator::default().scene(&model.doc);
                good += 1;
            }
        }
    }
    assert!(good > 300, "{good}");
}
