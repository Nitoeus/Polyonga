//! Files with very many or very long parts of shape keys: detailed ones keep everything, and
//! hostile ones neither hang nor fill the memory.

mod common;

use common::builder::Builder;
use common::reading::{read, rig};
use common::records::*;
use glam::Vec3;
use polyonga_core::clip::MAX_LENGTH;
use polyonga_export::{Imported, glb_import};
use serde_json::json;
use std::collections::HashSet;
use std::time::Instant;

const CORNERS: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
const MANY_MOVEMENTS: &str = "there were too many movements of shape keys, so some were left out";

fn read_glb(file: &Builder) -> Imported {
    let bytes = file.bytes();
    let start = Instant::now();
    let out = glb_import::read(&bytes, "x").unwrap();
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    out
}

/// A square with shape keys on many nodes below a group.
fn crowd(nodes: usize, keys: usize) -> Builder {
    let mut file = Builder::square();
    let ways = file.points(&[Vec3::ZERO, Vec3::ZERO, Vec3::Y, Vec3::Y]);
    file.json["meshes"][0]["primitives"][0]["targets"] = json!(vec![json!({ "POSITION": ways }); keys]);
    file.json["nodes"] = std::iter::once(json!({ "children": (1..=nodes).collect::<Vec<_>>() }))
        .chain((0..nodes).map(|_| json!({ "mesh": 0 })))
        .collect();
    file
}

#[test]
fn long_names_are_cut_and_stay_different() {
    let mut file = crowd(2000, 300);
    let long = "\u{e9}".repeat(10_000);
    let names: Vec<String> = (0..300).map(|i| format!("{long}{i}")).collect();
    file.json["meshes"][0]["extras"] = json!({ "targetNames": names });
    file.json["meshes"][0]["name"] = json!(long);
    let model = read_glb(&file);
    let objects = model.doc.objects();
    assert_eq!(objects.len(), 2001);
    let first = objects.iter().find(|o| !o.morphs().is_empty()).unwrap();
    let names: HashSet<&str> = first.morphs().iter().map(|k| k.name.as_str()).collect();
    assert_eq!(names.len(), 300);
    assert!(names.iter().all(|n| n.chars().count() < 130 && n.starts_with("\u{e9}\u{e9}")));
    assert!(objects.iter().all(|o| o.name.chars().count() < 130));
    // Each key needs room, even when it hardly moves any points.
    let keys: usize = objects.iter().map(|o| o.morphs().len()).sum();
    assert!(keys < 400_000 && model.notes.iter().any(|n| n.contains("too many shape keys")), "{keys}");
}

#[test]
fn empty_animations_cost_nothing() {
    let mut file = crowd(4000, 1);
    let (input, output) = (file.floats("SCALAR", &[0.0, 1.0]), file.floats("SCALAR", &[0.0, 1.0]));
    let move_one = |node: usize| json!({ "sampler": 0, "target": { "node": node, "path": "weights" } });
    let sampler = json!({ "input": input, "output": output });
    let talk = json!({ "name": "talk", "samplers": [sampler], "channels": [move_one(1), move_one(4000)] });
    let lost = json!({ "channels": [{ "sampler": 9, "target": { "path": "weights" } }] });
    let all = std::iter::once(talk).chain(vec![json!({}); 200_000]).chain(vec![lost; 50_000]);
    file.json["animations"] = all.collect();
    let model = read_glb(&file);
    let rig = model.doc.objects().iter().find_map(|o| o.rig.as_ref()).unwrap();
    assert_eq!(rig.clips().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["talk"]);
}

/// A surface (`id` + 1) on an object (`id`) with a deformer (`id` + 2) for shape keys.
fn surface(id: i64, shape: Vec<Record>, objects: &mut Vec<Record>, ties: &mut Vec<Record>) {
    objects.push(object("Model", id, "Mesh", vec![]));
    objects.push(object("Geometry", id + 1, "Mesh", shape));
    objects.push(object("Deformer", id + 2, "BlendShape", vec![]));
    ties.extend([tie(id, 0, ""), tie(id + 1, id, ""), tie(id + 2, id + 1, "")]);
}

fn triangle_parts() -> Vec<Record> {
    vec![reals("Vertices", CORNERS.as_flattened()), longs("PolygonVertexIndex", &[0, 1, -3])]
}

fn channel(id: i64, name: &str, deformer: i64, shape: i64, objects: &mut Vec<Record>, ties: &mut Vec<Record>) {
    let weights = vec![settings(&[("DeformPercent", &[0.0])]), reals("FullWeights", &[100.0])];
    objects.push(named("Deformer", id, name, "BlendShapeChannel", weights));
    ties.extend([tie(id, deformer, ""), tie(shape, id, "")]);
}

fn packed(objects: Vec<Record>, ties: Vec<Record>) -> Vec<u8> {
    let [objects, ties] = body(objects, ties);
    Form { version: 7700, is_packed: true }.file(&[global(&[("UnitScaleFactor", &[100.0])]), objects, ties])
}

#[test]
fn detailed_characters_keep_all_keys() {
    const SIDE: usize = 173;
    const KEYS: i64 = 140;
    let point = |i: usize| [(i % (SIDE + 1)) as f64, (i / (SIDE + 1)) as f64, 0.0].map(|n| n * 0.01);
    let count = (SIDE + 1) * (SIDE + 1);
    let places: Vec<f64> = (0..count).flat_map(point).collect();
    let square = |i: usize| {
        let at = i / SIDE * (SIDE + 1) + i % SIDE;
        [at, at + 1, !(at + SIDE + 2), at, at + SIDE + 2, !(at + SIDE + 1)].map(|n| n as i64)
    };
    let corners: Vec<i64> = (0..SIDE * SIDE).flat_map(square).collect();
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    surface(1, vec![reals("Vertices", &places), longs("PolygonVertexIndex", &corners)], &mut objects, &mut ties);
    for i in 0..KEYS {
        let parts = vec![longs("Indexes", &[i * 200]), reals("Vertices", &[0.0, 0.0, 1.0])];
        objects.push(object("Geometry", 1000 + i, "Shape", parts));
        channel(2000 + i, &format!("key {i}"), 3, 1000 + i, &mut objects, &mut ties);
    }
    let copy = read(&packed(objects, ties)).unwrap();
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    let keys = copy.doc.objects()[0].morphs();
    assert_eq!(keys.len(), KEYS as usize);
    assert!(keys.iter().all(|k| k.moves.len() == count && k.moves.iter().filter(|m| **m == Vec3::Z).count() == 1));
}

#[test]
fn long_lists_of_points_are_not_read_in_vain() {
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    // One shape with a single way and far more points, for thousands of shape keys.
    let parts = vec![longs("Indexes", &vec![0; 4_000_000]), reals("Vertices", &[0.0, 0.0, 1.0])];
    objects.push(object("Geometry", 5, "Shape", parts));
    for i in 1..=10 {
        surface(i * 10_000, triangle_parts(), &mut objects, &mut ties);
        for k in 0..300 {
            channel(i * 10_000 + 10 + k, &format!("key {k}"), i * 10_000 + 2, 5, &mut objects, &mut ties);
        }
    }
    let copy = read(&packed(objects, ties)).unwrap();
    assert!(copy.doc.objects().iter().all(|o| o.morphs().len() == 300));
}

/// Ties a curve (`id` + 1) to a setting of an object in a layer.
fn curve(id: i64, layer: i64, to: (i64, &str), part: &str, curve: i64) -> (Record, [Record; 3]) {
    (object("AnimationCurveNode", id, "", vec![]), [tie(id, layer, ""), tie(id, to.0, to.1), tie(curve, id, part)])
}

fn keys(id: i64, seconds: &[f64], values: &[f64]) -> Record {
    let times: Vec<i64> = seconds.iter().map(|s| (s * SECOND) as i64).collect();
    object("AnimationCurve", id, "", vec![longs("KeyTime", &times), reals("KeyValueFloat", values)])
}

#[test]
fn bones_still_move_without_room_for_shape_keys() {
    const KEYS: i64 = 300;
    let end = f64::from(MAX_LENGTH) / 30.0;
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    surface(10, triangle_parts(), &mut objects, &mut ties);
    objects.extend([
        object("Model", 1, "LimbNode", vec![]),
        object("Deformer", 20, "Skin", vec![]),
        cluster(21, &[0, 1, 2], moved(0.0, 0.0, 0.0), moved(0.0, 0.0, 0.0)),
        object("Geometry", 5, "Shape", vec![longs("Indexes", &[1]), reals("Vertices", &[0.0, 0.0, 1.0])]),
        keys(6, &[0.0, end], &[0.0, 90.0]),
        keys(7, &[0.0, end], &[0.0, 100.0]),
        keys(8, &[0.0, end], &[0.0, 0.0]),
    ]);
    ties.extend([tie(1, 0, ""), tie(20, 11, ""), tie(21, 20, ""), tie(1, 21, "")]);
    for k in 0..KEYS {
        channel(1000 + k, &format!("key {k}"), 12, 5, &mut objects, &mut ties);
    }
    for clip in 1..=7 {
        let at = clip * 10_000;
        objects.extend([object("AnimationStack", at, "", vec![]), object("AnimationLayer", at + 1, "", vec![])]);
        ties.push(tie(at + 1, at, ""));
        let bone = curve(at + 2, at + 1, (1, "Lcl Rotation"), "d|Z", 6);
        // Those that stay as they are need no room.
        let form = |k: i64| {
            let own = if clip == 1 { 8 } else { 7 };
            curve(at + 10 + k, at + 1, (1000 + k, "DeformPercent"), "d|DeformPercent", own)
        };
        for (node, own) in std::iter::once(bone).chain((0..KEYS).map(form)) {
            objects.push(node);
            ties.extend(own);
        }
    }
    let copy = read(&packed(objects, ties)).unwrap();
    assert_eq!(copy.notes, [MANY_MOVEMENTS]);
    let rig = rig(&copy);
    let bone = rig.bones()[0].id;
    let shapes = |clip: &polyonga_core::Clip| clip.tracks().iter().filter(|t| t.bone != bone).count();
    assert!(rig.clips().len() == 7 && rig.clips().iter().all(|c| c.track(bone).is_some()));
    let found: Vec<usize> = rig.clips().iter().map(|c| shapes(c)).collect();
    assert_eq!((found[0], &found[1..6]), (0, &[KEYS as usize; 5][..]));
    assert!((1..KEYS as usize).contains(&found[6]), "{found:?}");
}

#[test]
fn many_keys_with_one_name_get_numbers_quickly() {
    const COUNT: i64 = 12_000;
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    objects.push(object("Geometry", 5, "Shape", vec![longs("Indexes", &[1]), reals("Vertices", &[0.0, 0.0, 1.0])]));
    objects.extend([object("AnimationStack", 6, "", vec![]), object("AnimationLayer", 7, "", vec![])]);
    ties.push(tie(7, 6, ""));
    for i in 1..=COUNT {
        let id = i * 10;
        // Every one of them moves in another way.
        surface(id, triangle_parts(), &mut objects, &mut ties);
        channel(id + 3, "a", id + 2, 5, &mut objects, &mut ties);
        objects.push(keys(id + 4, &[0.0, 1.0], &[0.0, 1.0 + i as f64 / 1000.0]));
        let (node, own) = curve(id + 5, 7, (id + 3, "DeformPercent"), "d|DeformPercent", id + 4);
        objects.push(node);
        ties.extend(own);
    }
    assert!(read(&packed(objects, ties)).unwrap_err().contains("more than 5000 parts"));
}

#[test]
fn tiny_parts_need_room_for_their_keys() {
    const PARTS: i64 = 3000;
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    let corners: Vec<i64> = (0..PARTS).flat_map(|_| [0, 1, -3]).collect();
    let layer = vec![
        note("MappingInformationType", "ByPolygon"),
        note("ReferenceInformationType", "IndexToDirect"),
        longs("Materials", &(0..PARTS).collect::<Vec<_>>()),
    ];
    let shape = vec![
        reals("Vertices", CORNERS.as_flattened()),
        longs("PolygonVertexIndex", &corners),
        Record("LayerElementMaterial", vec![long(0)], layer),
    ];
    surface(1, shape, &mut objects, &mut ties);
    for i in 0..PARTS {
        objects.push(object("Material", 10_000 + i, "", vec![]));
        ties.push(tie(10_000 + i, 1, ""));
    }
    objects.push(object("Geometry", 5, "Shape", vec![longs("Indexes", &[1]), reals("Vertices", &[0.0, 0.0, 1.0])]));
    for k in 0..300 {
        channel(1000 + k, &format!("key {k}"), 3, 5, &mut objects, &mut ties);
    }
    let copy = read(&packed(objects, ties)).unwrap();
    let keys = copy.doc.objects()[0].morphs().len();
    assert!((100..300).contains(&keys) && copy.notes.iter().any(|n| n.contains("too many shape keys")), "{keys}");
}
