//! Clips that move the shape keys of FBX files, as Maya, 3ds Max and Blender write them. All of
//! these need shape keys in the reader of GLB files as well.

mod common;

use common::keys::talking;
use common::reading::{read, rig};
use common::records::*;
use glam::Vec3;
use polyonga_core::{Document, Rig};
use polyonga_export::{Imported, Options, Selection, fbx};

const CORNERS: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// Keys in whole seconds and percent, and what the way to the next key is.
type Keys<'a> = (&'a [f64], i64);

/// A shape (100, 200 and so on) with one shape key, whose layers have these curves.
struct Face<'a> {
    id: i64,
    key: &'a str,
    percent: f64,
    weights: &'a [f64],
    layers: &'a [Keys<'a>],
}

/// A file with a clip that moves these shapes.
fn faces(all: &[Face], settings_of_layers: &[(&str, i64)]) -> Imported {
    let layers = all.iter().map(|f| f.layers.len()).max().unwrap_or(0) as i64;
    let mut objects = vec![object("AnimationStack", 1, "", vec![])];
    let mut ties = Vec::new();
    for layer in 0..layers {
        let own = if layer == 0 { &[] } else { settings_of_layers };
        objects.push(object("AnimationLayer", 10 + layer, "", vec![choices(own)]));
        ties.push(tie(10 + layer, 1, ""));
    }
    for face in all {
        let id = face.id;
        let weights = vec![settings(&[("DeformPercent", &[face.percent])]), reals("FullWeights", face.weights)];
        objects.extend([
            object("Model", id, "Mesh", vec![]),
            triangle(id + 1, CORNERS, vec![]),
            named("Deformer", id + 2, "blendShape1", "BlendShape", vec![]),
            named("Deformer", id + 3, &format!("blendShape1.{}", face.key), "BlendShapeChannel", weights),
        ]);
        ties.extend([tie(id, 0, ""), tie(id + 1, id, ""), tie(id + 2, id + 1, ""), tie(id + 3, id + 2, "")]);
        for i in 0..face.weights.len() as i64 {
            let way = [0.0, 0.0, face.weights[i as usize] / 100.0];
            let parts = vec![longs("Indexes", &[1]), reals("Vertices", &way)];
            objects.push(object("Geometry", id + 10 + i, "Shape", parts));
            ties.push(tie(id + 10 + i, id + 3, ""));
        }
        for (i, (values, way)) in face.layers.iter().enumerate() {
            let (node, curve) = (id + 20 + i as i64, id + 30 + i as i64);
            let times: Vec<i64> = (0..values.len() as i64).map(|s| s * SECOND as i64).collect();
            let keys = vec![
                longs("KeyTime", &times),
                reals("KeyValueFloat", values),
                longs("KeyAttrFlags", &[*way]),
                reals("KeyAttrDataFloat", &[0.0; 4]),
                longs("KeyAttrRefCount", &[values.len() as i64]),
            ];
            let still = settings(&[("d|DeformPercent", &[values[0]])]);
            objects.push(named("AnimationCurveNode", node, "DeformPercent", "", vec![still]));
            objects.push(object("AnimationCurve", curve, "", keys));
            ties.extend([
                tie(node, 10 + i as i64, ""),
                tie(node, id + 3, "DeformPercent"),
                tie(curve, node, "d|DeformPercent"),
            ]);
        }
    }
    read(&file(objects, ties)).unwrap()
}

fn value(rig: &Rig, key: &str, frame: f32) -> f32 {
    let shape = rig.find_shape(key).unwrap();
    let clip = &rig.clips()[0];
    clip.track(shape.id).unwrap().at(frame, clip.length, clip.loops).1.x
}

fn face<'a>(id: i64, key: &'a str, layers: &'a [Keys<'a>]) -> Face<'a> {
    Face { id, key, percent: 0.0, weights: &[100.0], layers }
}

fn assert_values(copy: &Imported, key: &str, wanted: &[(f32, f32)]) {
    let rig = rig(copy);
    for &(frame, wanted) in wanted {
        let found = value(&rig, key, frame);
        assert!((found - wanted).abs() < 5e-3, "{key} at {frame}: {found} instead of {wanted}");
    }
}

const LINE: i64 = 4;
const HOLD: i64 = 2;
/// A curved way with flat ends, whose slopes are given.
const CURVE: i64 = 8 | 1 << 10;

#[test]
fn curves_are_in_percent() {
    let copy = faces(&[face(100, "smile", &[(&[0.0, 100.0, 50.0], LINE)])], &[]);
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    assert_values(&copy, "smile", &[(0.0, 0.0), (15.0, 0.5), (30.0, 1.0), (60.0, 0.5)]);
    assert_eq!(rig(&copy).bones().len(), 1, "shapes without a skeleton get a single bone");
    let copy = faces(&[face(100, "smile", &[(&[0.0, 100.0], CURVE)])], &[]);
    assert_values(&copy, "smile", &[(7.5, 0.15625), (15.0, 0.5), (22.5, 0.84375)]);
    let copy = faces(&[face(100, "smile", &[(&[20.0, 100.0, 0.0], HOLD)])], &[]);
    assert_values(&copy, "smile", &[(0.0, 0.2), (29.0, 0.2), (30.0, 1.0), (59.5, 1.0), (60.0, 0.0)]);
}

#[test]
fn layers_add_to_shape_keys() {
    let both: &[Keys] = &[(&[20.0, 20.0], LINE), (&[0.0, 60.0], LINE)];
    assert_values(&faces(&[face(100, "smile", both)], &[]), "smile", &[(0.0, 0.2), (30.0, 0.8)]);
    let half = [("BlendMode", 2), ("Weight", 50)];
    assert_values(&faces(&[face(100, "smile", both)], &half), "smile", &[(0.0, 0.1), (30.0, 0.4)]);
}

#[test]
fn steps_before_the_whole_form_are_left_out() {
    // The whole form is reached at 80 percent.
    let layers: &[Keys] = &[(&[0.0, 80.0], LINE)];
    let steps = Face { id: 100, key: "smile", percent: 40.0, weights: &[30.0, 80.0], layers };
    let copy = faces(&[steps], &[]);
    assert!(copy.notes.iter().any(|n| n.contains("steps between")), "{:?}", copy.notes);
    assert_values(&copy, "smile", &[(0.0, 0.0), (30.0, 1.0)]);
    let object = copy.doc.objects().iter().find(|o| !o.morphs().is_empty()).unwrap();
    assert!((object.morphs()[0].value - 0.5).abs() < 1e-5);
}

#[test]
fn shapes_with_the_same_key_move_alone() {
    let (up, down): (&[Keys], &[Keys]) = (&[(&[0.0, 100.0], LINE)], &[(&[100.0, 0.0], LINE)]);
    let names = |copy: &Imported| rig(copy).shapes().iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    // Teeth and face share their movement.
    assert_eq!(names(&faces(&[face(100, "smile", up), face(200, "smile", up)], &[])), ["smile"]);
    let copy = faces(&[face(100, "smile", up), face(200, "smile", down), face(300, "smile", up)], &[]);
    assert_eq!(names(&copy), ["smile", "smile_2"]);
    assert_values(&copy, "smile", &[(0.0, 0.0), (30.0, 1.0)]);
    assert_values(&copy, "smile_2", &[(0.0, 1.0), (30.0, 0.0)]);
}

#[test]
fn very_long_names_still_move() {
    let long = "smile".repeat(1000);
    let (up, down): (&[Keys], &[Keys]) = (&[(&[0.0, 100.0], LINE)], &[(&[100.0, 0.0], LINE)]);
    let copy = faces(&[face(100, &long, up), face(200, &long, down)], &[]);
    let names: Vec<String> = rig(&copy).shapes().iter().map(|s| s.name.clone()).collect();
    assert!(names.len() == 2 && names.iter().all(|n| n.len() < 110), "{names:?}");
    assert_eq!(names[1], format!("{}_2", names[0]));
    assert_values(&copy, &names[0], &[(0.0, 0.0), (30.0, 1.0)]);
    assert_values(&copy, &names[1], &[(0.0, 1.0), (30.0, 0.0)]);
}

#[test]
fn damaged_files_with_shape_keys_stop_nothing() {
    let (doc, _): (Document, _) = talking(Vec3::ONE);
    let options = Options { skeleton: true, ..Options::default() };
    let bytes = fbx::encode(&doc, &Selection::new(&doc, None).unwrap(), options).unwrap();
    for end in (0..bytes.len()).step_by(bytes.len() / 60 + 1) {
        _ = read(&bytes[..end]);
    }
    for at in (27..bytes.len()).step_by(bytes.len() / 250 + 1) {
        for value in [0, 0x7f, 0xff] {
            let mut bytes = bytes.clone();
            bytes[at] = value;
            _ = read(&bytes);
        }
    }
}
