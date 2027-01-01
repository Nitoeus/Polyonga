//! FBX files as other programs write them, and files that are made to do harm.

mod common;

use common::models::shown;
use common::reading::*;
use common::records::*;
use glam::vec3;
use polyonga_core::Stance;
use polyonga_export::Imported;

/// Hips (1) and a leg (2) below them, a jacket that only knows the hips, and trousers. The file
/// was saved while the leg was turned.
fn person(objects: Vec<Record>, ties: Vec<Record>) -> Vec<u8> {
    let far = moved(0.0, 1.0, 0.0);
    let turned: &[(&str, &[f64])] = &[("Lcl Translation", &[0.0, -1.0, 0.0]), ("Lcl Rotation", &[0.0, 0.0, 90.0])];
    let mut all = vec![
        object("Model", 1, "LimbNode", vec![]),
        object("Model", 2, "LimbNode", vec![settings(turned)]),
        object("Model", 3, "Mesh", vec![]),
        object("Model", 4, "Mesh", vec![]),
        triangle(5, [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![]),
        triangle(6, [[0.0, -2.0, 0.0], [0.5, -2.0, 0.0], [0.0, -1.0, 0.5]], vec![]),
        object("Deformer", 7, "Skin", vec![]),
        object("Deformer", 8, "Skin", vec![]),
        cluster(9, &[0, 1, 2], moved(0.0, 0.0, 0.0), moved(0.0, 0.0, 0.0)),
        cluster(10, &[0, 1, 2], far, moved(0.0, -1.0, 0.0)),
    ];
    all.extend(objects);
    let pairs = [(1, 0), (2, 1), (3, 0), (4, 0), (5, 3), (6, 4), (7, 5), (8, 6), (9, 7), (10, 8), (1, 9), (2, 10)];
    file(all, pairs.iter().map(|&(a, b)| tie(a, b, "")).chain(ties).collect())
}

/// A clip (20) with one layer (21) that turns the leg, with keys at these seconds.
fn clip(keys: &[(f64, f64)], range: &[(&str, i64)]) -> (Vec<Record>, Vec<Record>) {
    let count = [keys.len() as i64];
    let curve = vec![
        longs("KeyTime", &keys.iter().map(|k| (k.0 * SECOND) as i64).collect::<Vec<_>>()),
        reals("KeyValueFloat", &keys.iter().map(|k| k.1).collect::<Vec<_>>()),
        longs("KeyAttrFlags", &[4]),
        reals("KeyAttrDataFloat", &[0.0; 4]),
        longs("KeyAttrRefCount", &count),
    ];
    let objects = vec![
        object("AnimationStack", 20, "", vec![choices(range)]),
        object("AnimationLayer", 21, "", vec![]),
        object("AnimationCurveNode", 22, "", vec![settings(&[("d|X", &[0.0]), ("d|Y", &[0.0]), ("d|Z", &[90.0])])]),
        object("AnimationCurve", 23, "", curve),
    ];
    let ties = vec![tie(21, 20, ""), tie(22, 21, ""), tie(22, 2, "Lcl Rotation"), tie(23, 22, "d|Z")];
    (objects, ties)
}

#[test]
fn parts_of_a_person_share_their_bones() {
    let copy = read(&person(vec![], vec![])).unwrap();
    // The end of the leg turned to the side.
    let triangles = shown(&copy.doc, Stance::Own);
    assert!(has_corner(&triangles, vec3(1.0, -1.0, 0.0)), "{triangles:?}");
    assert!(has_corner(&triangles, vec3(1.0, 0.0, 0.0)), "the jacket stays");
}

#[test]
fn long_clips_keep_their_movement() {
    // 100 seconds with keys that only fit to 120 frames per second.
    let (objects, ties) = clip(&[(0.0, 0.0), (1.0 / 120.0, 0.0), (50.0, 90.0), (100.0, 0.0)], &[]);
    let copy = read(&person(objects, ties)).unwrap();
    let clip = &rig(&copy).clips()[0].clone();
    assert_eq!((clip.rate, clip.length), (30, 3000));
    assert!(has_corner(&posed(&copy, 1500.0), vec3(1.0, -1.0, 0.0)));
    // Ten hours cannot be kept, and the user hears about it.
    let (objects, ties) = self::clip(&[(0.0, 0.0), (36_000.0, 90.0)], &[]);
    let copy = read(&person(objects, ties)).unwrap();
    assert!(rig(&copy).clips().is_empty() && copy.notes.iter().any(|n| n.contains("too long")), "{:?}", copy.notes);
}

#[test]
fn only_the_played_part_of_a_clip_is_read() {
    let range = [("LocalStart", SECOND as i64), ("LocalStop", (2.0 * SECOND) as i64)];
    let (objects, ties) = clip(&[(0.0, 0.0), (1.0, 90.0), (3.0, 90.0)], &range);
    let copy = read(&person(objects, ties)).unwrap();
    assert_eq!(rig(&copy).clips()[0].length, 30);
    assert!(has_corner(&posed(&copy, 0.0), vec3(1.0, -1.0, 0.0)));
}

#[test]
fn a_layer_adds_to_the_one_below() {
    // The first layer only holds the leg at 90 degrees, the second one adds up to 90.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (1.0, 90.0)], &[]);
    objects.push(object("AnimationLayer", 24, "", vec![]));
    let still = settings(&[("d|X", &[0.0]), ("d|Y", &[0.0]), ("d|Z", &[90.0])]);
    objects.push(object("AnimationCurveNode", 25, "", vec![still]));
    ties.drain(..2);
    ties.extend([tie(24, 20, ""), tie(21, 20, ""), tie(25, 24, ""), tie(25, 2, "Lcl Rotation"), tie(22, 21, "")]);
    let copy = read(&person(objects, ties)).unwrap();
    assert!(has_corner(&posed(&copy, 0.0), vec3(1.0, -1.0, 0.0)));
    assert!(has_corner(&posed(&copy, 30.0), vec3(0.0, 0.0, 0.0)), "{:?}", posed(&copy, 30.0));
}

#[test]
fn cameras_do_not_hold_what_they_look_at() {
    let objects = vec![
        object("Model", 1, "Camera", vec![]),
        object("Model", 2, "Mesh", vec![]),
        triangle(3, [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![]),
    ];
    let ties = vec![tie(2, 1, "LookAtProperty"), tie(2, 0, ""), tie(1, 2, ""), tie(3, 2, "")];
    let doc = read(&file(objects, ties)).unwrap().doc;
    assert_eq!(doc.objects().len(), 1);
}

#[test]
fn a_corner_without_a_place_keeps_the_picture() {
    let layer = Record(
        "LayerElementUV",
        vec![],
        vec![
            Record("MappingInformationType", vec![text("ByPolygonVertex")], vec![]),
            Record("ReferenceInformationType", vec![text("IndexToDirect")], vec![]),
            reals("UV", &[0.25, 0.25, 0.75, 0.25]),
            longs("UVIndex", &[0, 1, -1]),
        ],
    );
    let shape = triangle(2, [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![layer]);
    let bytes = file(vec![object("Model", 1, "Mesh", vec![]), shape], vec![tie(1, 0, ""), tie(2, 1, "")]);
    assert!(read(&bytes).unwrap().doc.objects()[0].unwrap.is_some());
}

#[test]
fn records_cannot_be_read_twice() {
    // Every record ends early, but its text reaches to the end of the file.
    let (count, size) = (30_000_usize, 19_usize);
    let mut bytes = head();
    let end = bytes.len() + count * size;
    for i in 0..count {
        let start = bytes.len();
        bytes.extend((((start + size) as u32).to_le_bytes()).into_iter().chain(1_u32.to_le_bytes()).chain([0; 4]));
        bytes.extend([1, b'x', b'S']);
        let left = (end - start - size) as u32;
        bytes.extend(left.to_le_bytes());
        assert_eq!(bytes.len() - start, size, "{i}");
    }
    assert!(read(&bytes).unwrap_err().contains("damaged"));
}

#[test]
fn small_files_cannot_make_large_models() {
    let faces = |count: usize| longs("PolygonVertexIndex", &[0, 1, -3].repeat(count));
    let points = reals("Vertices", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    let mut objects = vec![object("Geometry", 1, "Mesh", vec![points, faces(50_000)])];
    let mut ties = Vec::new();
    for i in 0..2000 {
        let place = settings(&[("GeometricTranslation", &[i as f64, 0.0, 0.0])]);
        objects.push(object("Model", 10 + i, "Mesh", vec![place]));
        ties.extend([tie(10 + i, 0, ""), tie(1, 10 + i, "")]);
    }
    assert!(read(&file(objects, ties)).unwrap_err().contains("more than 200000 faces"));

    // The same weights again and again.
    let points: Vec<i64> = (0..100_000).map(|i| i % 3).collect();
    let again = |child, parent| (0..500).map(move |i| tie(child, parent, &format!("{i}")));
    let bytes = person(
        vec![cluster(30, &points, moved(0.0, 0.0, 0.0), moved(0.0, 0.0, 0.0))],
        again(30, 7).chain(again(7, 5)).chain([tie(1, 30, "")]).collect(),
    );
    read(&bytes).unwrap();
}

/// Values of one layer for the leg: held at a number, or keys at whole seconds.
enum Leg {
    Held(f64),
    Keys(&'static [f64]),
}

/// A clip whose layers turn the leg, with their settings.
fn layered(layers: &[(Leg, &[(&str, i64)])]) -> Imported {
    let mut objects = vec![object("AnimationStack", 20, "", vec![])];
    let mut ties = Vec::new();
    for (i, (leg, choice)) in layers.iter().enumerate() {
        let id = 30 + i as i64 * 10;
        let held = if let Leg::Held(z) = leg { *z } else { 0.0 };
        let still = settings(&[("d|X", &[0.0]), ("d|Y", &[0.0]), ("d|Z", &[held])]);
        objects.push(object("AnimationLayer", id, "", vec![choices(choice)]));
        objects.push(object("AnimationCurveNode", id + 1, "", vec![still]));
        ties.extend([tie(id, 20, ""), tie(id + 1, id, ""), tie(id + 1, 2, "Lcl Rotation")]);
        if let Leg::Keys(values) = leg {
            let times: Vec<i64> = (0..values.len() as i64).map(|s| s * SECOND as i64).collect();
            let keys = vec![longs("KeyTime", &times), reals("KeyValueFloat", values)];
            objects.push(object("AnimationCurve", id + 2, "", keys));
            ties.push(tie(id + 2, id + 1, "d|Z"));
        }
    }
    read(&person(objects, ties)).unwrap()
}

/// The end of the leg when it is turned so many degrees to the side.
fn assert_leg(copy: &Imported, frame: f32, degrees: f32) {
    let (x, y) = degrees.to_radians().sin_cos();
    let triangles = posed(copy, frame);
    assert!(has_corner(&triangles, vec3(x, -1.0 - y, 0.0)), "{degrees} at {frame}: {triangles:?}");
}

#[test]
fn layers_become_one_movement() {
    let add: &[(&str, i64)] = &[];
    // A held turn on top of a movement.
    let copy = layered(&[(Leg::Keys(&[0.0, 60.0]), &[]), (Leg::Held(30.0), add)]);
    assert_leg(&copy, 0.0, 30.0);
    assert_leg(&copy, 30.0, 90.0);
    // Half of a layer that takes the place of others, and one that has no part in it.
    let half: &[(&str, i64)] = &[("BlendMode", 2), ("Weight", 50)];
    let copy = layered(&[(Leg::Held(20.0), &[]), (Leg::Keys(&[0.0, 100.0]), half)]);
    assert_leg(&copy, 0.0, 10.0);
    assert_leg(&copy, 30.0, 60.0);
    let none: &[(&str, i64)] = &[("BlendMode", 2), ("Weight", 0)];
    assert_leg(&layered(&[(Leg::Keys(&[0.0, 50.0]), &[]), (Leg::Keys(&[90.0, 0.0]), none)]), 30.0, 50.0);
    // Three in a row.
    let by_angle: &[(&str, i64)] = &[("RotationAccumulationMode", 1)];
    let copy = layered(&[(Leg::Held(90.0), &[]), (Leg::Held(0.0), add), (Leg::Keys(&[0.0, 30.0]), by_angle)]);
    assert_leg(&copy, 0.0, 90.0);
    assert_leg(&copy, 30.0, 120.0);
}

#[test]
fn bones_can_be_held_in_another_place() {
    // The hips move, and the leg has only a value.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (1.0, 1.0)], &[]);
    ties[2] = tie(22, 1, "Lcl Translation");
    ties[3] = tie(23, 22, "d|X");
    objects.push(object("AnimationCurveNode", 25, "", vec![settings(&[("d|Z", &[0.0])])]));
    ties.extend([tie(25, 21, ""), tie(25, 2, "Lcl Rotation")]);
    // Only the hips have a third number, which stays.
    objects[2] = object("AnimationCurveNode", 22, "", vec![settings(&[("d|Y", &[0.0]), ("d|Z", &[0.0])])]);
    let copy = read(&person(objects, ties)).unwrap();
    let triangles = posed(&copy, 0.0);
    assert!(has_corner(&triangles, vec3(0.0, -2.0, 0.0)), "{triangles:?}");
}

#[test]
fn clips_are_read_although_others_are_too_long() {
    // The played time is that of a whole scene here.
    let range = [("LocalStart", 0), ("LocalStop", (5000.0 * SECOND) as i64)];
    let (objects, ties) = clip(&[(0.0, 0.0), (3.0, 90.0)], &range);
    assert_eq!(rig(&read(&person(objects, ties)).unwrap()).clips()[0].length, 90);

    // Thousands of clips use the same layer with thousands of movements.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (1.0, 90.0)], &[]);
    for i in 0..12_000 {
        objects.push(object("AnimationStack", 100_000 + i, "", vec![]));
        objects.push(object("AnimationCurveNode", 200_000 + i, "", vec![]));
        ties.extend([tie(21, 100_000 + i, ""), tie(200_000 + i, 21, "")]);
    }
    let copy = read(&person(objects, ties)).unwrap();
    assert!(!rig(&copy).clips().is_empty() && copy.notes.iter().any(|n| n.contains("too long")), "{:?}", copy.notes);
}

#[test]
fn surfaces_cannot_have_thousands_of_bones() {
    let mut objects = Vec::new();
    let mut ties = Vec::new();
    for i in 0..5000 {
        objects.push(object("Model", 1000 + i, "LimbNode", vec![]));
        objects.push(cluster(10_000 + i, &[], moved(0.0, 0.0, 0.0), moved(0.0, 0.0, 0.0)));
        ties.extend([tie(1000 + i, 0, ""), tie(1000 + i, 10_000 + i, ""), tie(10_000 + i, 7, "")]);
    }
    assert!(read(&person(objects, ties)).unwrap_err().contains("256 bones"));

    // Neither do objects that have nothing to do with the bones cost time.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (300.0, 90.0)], &[]);
    for i in 0..20_000 {
        objects.push(object("Model", 1000 + i, "Null", vec![]));
        ties.push(tie(1000 + i, 0, ""));
    }
    assert_eq!(rig(&read(&person(objects, ties)).unwrap()).clips()[0].length, 9000);
}

#[test]
fn ties_that_are_made_again_cost_no_time() {
    // The same skin and the same bone with thousands of names for the tie.
    let again = |child, parent| (0..20_000).map(move |i| tie(child, parent, &format!("{i}")));
    read(&person(vec![], again(9, 7).chain(again(7, 5)).collect())).unwrap();

    // Clips that share a layer with thousands of ties to nothing.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (1.0, 90.0)], &[]);
    for i in 0..15_000 {
        objects.push(object("AnimationStack", 100_000 + i, "", vec![]));
        ties.extend([tie(21, 100_000 + i, ""), tie(500_000 + i, 21, "")]);
    }
    read(&person(objects, ties)).unwrap();

    // Thousands of turns of the same bone.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (300.0, 90.0)], &[]);
    for i in 0..10_000 {
        objects.push(object("AnimationCurveNode", 200_000 + i, "", vec![]));
        let id = 200_000 + i;
        ties.extend([tie(id, 21, ""), tie(id, 2, "Lcl Rotation"), tie(23, id, "d|Z")]);
    }
    let copy = read(&person(objects, ties)).unwrap();
    assert!(rig(&copy).clips().is_empty() && copy.notes.iter().any(|n| n.contains("too long")), "{:?}", copy.notes);
}

#[test]
fn long_lists_of_settings_cost_no_time() {
    // Thousands of clips look at the same node, which has very many settings.
    let (mut objects, mut ties) = clip(&[(0.0, 0.0), (1.0, 90.0)], &[]);
    let many: Vec<(&str, &[f64])> = vec![("other", &[1.0]); 100_000];
    objects.push(object("AnimationCurveNode", 90, "", vec![settings(&many)]));
    ties.extend([tie(90, 21, ""), tie(90, 2, "Lcl Scaling")]);
    for i in 0..5_000 {
        objects.push(object("AnimationStack", 100_000 + i, "", vec![]));
        ties.push(tie(21, 100_000 + i, ""));
    }
    read(&person(objects, ties)).unwrap();
}
