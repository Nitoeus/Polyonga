//! What becomes of surfaces and shape keys before the reader of GLB files sees them.

use super::{Collected, collect};
use glam::{Vec3, vec3};
use polyonga_core::morph::MOST_KEYS;
use records::*;
use serde_json::json;

#[allow(dead_code)]
#[path = "../../tests/common/records.rs"]
mod records;

const SQUARE: [f64; 12] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0];

/// A square (2) of two triangles on an object (1).
fn square(more: Vec<Record>, place: &[(&str, &[f64])]) -> Vec<Record> {
    let parts = vec![reals("Vertices", &SQUARE), longs("PolygonVertexIndex", &[0, 1, -3, 0, 2, -4])];
    vec![
        object("Model", 1, "Mesh", vec![settings(place)]),
        object("Geometry", 2, "Mesh", parts.into_iter().chain(more).collect()),
    ]
}

/// A channel: name, percent, and shapes as weight, points and ways.
type Channel<'a> = (&'a str, f64, &'a [(f64, &'a [i64], &'a [f64])]);

/// The square with channels (20 and so on) below a deformer (10).
fn forms(all: &[Channel], deformer: &str) -> (Vec<Record>, Vec<Record>) {
    let mut objects = vec![named("Deformer", 10, deformer, "BlendShape", vec![])];
    let mut ties = vec![tie(1, 0, ""), tie(2, 1, ""), tie(10, 2, "")];
    for (i, (name, percent, shapes)) in all.iter().enumerate() {
        let id = 20 + i as i64;
        let weights: Vec<f64> = shapes.iter().map(|s| s.0).collect();
        let parts = vec![settings(&[("DeformPercent", &[*percent])]), reals("FullWeights", &weights)];
        objects.push(named("Deformer", id, name, "BlendShapeChannel", parts));
        ties.push(tie(id, 10, ""));
        for (j, (_, points, ways)) in shapes.iter().enumerate() {
            let shape = 10_000 + 10 * id + j as i64;
            objects.push(object("Geometry", shape, "Shape", vec![longs("Indexes", points), reals("Vertices", ways)]));
            ties.push(tie(shape, id, ""));
        }
    }
    (objects, ties)
}

fn read(own: Vec<Record>, more: Vec<Record>, ties: Vec<Record>) -> Collected {
    collect(&file(own.into_iter().chain(more).collect(), ties), "x", None).unwrap()
}

/// Ways of all corners of a part for every shape key.
fn ways(out: &Collected, part: usize) -> Vec<Vec<Vec3>> {
    let part = &out.file.parts.meshes[0].primitives[part];
    let count = out.file.vectors(part.attributes["POSITION"]).unwrap().len();
    assert_eq!(part.sources.len(), count);
    let of_corners = |ways: Vec<Vec3>| part.sources.iter().map(|&i| ways[i as usize]).collect();
    part.targets.iter().map(|t| of_corners(out.file.vectors(t["POSITION"]).unwrap())).collect()
}

fn has_note(out: Collected, part: &str) -> bool {
    out.notes.list().iter().any(|n| n.contains(part))
}

#[test]
fn shape_keys_become_targets() {
    let by_face = vec![note("MappingInformationType", "ByPolygon"), longs("Materials", &[0, 1])];
    let layer = Record("LayerElementMaterial", vec![], by_face);
    let size: &[(&str, &[f64])] = &[("GeometricScaling", &[2.0, 1.0, 1.0]), ("Lcl Scaling", &[3.0, 3.0, 3.0])];
    let far = [0.5, 0.0, 1.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0];
    // Points that do not exist, a shape on the way to another, a channel without a shape, and
    // two with one name.
    let (mut objects, mut ties) = forms(
        &[
            ("blendShape1.smile", 50.0, &[(100.0, &[1, 9, -4], &far)]),
            ("blendShape1.gone", 10.0, &[]),
            ("blendShape1.blink", 0.0, &[(100.0, &[3], &[0.0, 2.0, 0.0]), (40.0, &[3], &[7.0, 7.0, 7.0])]),
            ("smile", 100.0, &[(0.0, &[], &[])]),
        ],
        "blendShape1",
    );
    objects.extend([30, 31].map(|id| object("Material", id, "", vec![])));
    ties.extend([tie(30, 1, ""), tie(31, 1, "")]);
    let out = read(square(vec![layer], size), objects, ties);
    let mesh = &out.file.parts.meshes[0];
    assert_eq!(mesh.extras, json!({ "targetNames": ["smile", "blink", "smile_2"] }));
    assert_eq!((mesh.weights.as_slice(), mesh.primitives.len()), ([0.5, 0.0, 1.0].as_slice(), 2));
    let none = [Vec3::ZERO; 3];
    assert_eq!(ways(&out, 0), [[Vec3::ZERO, vec3(1.0, 0.0, 1.0), Vec3::ZERO], none, none]);
    assert_eq!(ways(&out, 1), [none, [Vec3::ZERO, Vec3::ZERO, vec3(0.0, 2.0, 0.0)], none]);
    assert!(has_note(out, "steps between"));
}

#[test]
fn blender_has_shares_and_dots_in_names() {
    let both = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let (mut objects, ties) = forms(&[("Key.smile", 25.0, &[(100.0, &[1, 2], &both)])], "Key");
    objects[1].2[1] = reals("FullWeights", &[50.0, 100.0]);
    let [objects, ties] = body(square(vec![], &[]).into_iter().chain(objects).collect(), ties);
    let front = [note("Creator", "Blender (stable FBX IO) - 5.2.0"), global(&[("UnitScaleFactor", &[100.0])])];
    let records: Vec<Record> = front.into_iter().chain([objects, ties]).collect();
    let out = collect(&Form { version: 7400, is_packed: true }.file(&records), "x", None).unwrap();
    assert_eq!(out.file.parts.meshes[0].extras["targetNames"], json!(["Key.smile"]));
    assert_eq!(ways(&out, 0)[0][..3], [Vec3::ZERO, Vec3::X * 0.5, Vec3::X]);
}

#[test]
fn broken_shapes_do_no_harm() {
    let all: [Channel; 4] = [
        ("", f64::NAN, &[(f64::NAN, &[0, 1], &[f64::MAX, f64::NAN, 1.0])]),
        ("a", 1e300, &[(-5.0, &[0, 0, 1], &[1.0, 0.0, 0.0, 5.0])]),
        ("b", 0.0, &[(100.0, &[], &SQUARE)]),
        ("c", 0.0, &[(100.0, &[], &[1.0, 0.0, 0.0, 5.0])]),
    ];
    let (objects, ties) = forms(&all, "");
    let out = read(square(vec![], &[]), objects, ties);
    let mesh = &out.file.parts.meshes[0];
    assert_eq!(mesh.extras["targetNames"], json!(["Geometry10200", "a", "b", "c"]));
    assert!(mesh.weights.iter().all(|w| w.is_finite()), "{:?}", mesh.weights);
    // Without numbers of points there has to be a way for every one of them.
    let found = ways(&out, 0);
    assert_eq!((found[0][0], found[1][0], found[2][1], found[3][0]), (Vec3::ZERO, Vec3::X, Vec3::X, Vec3::ZERO));
}

#[test]
fn skeletons_that_stand_still_need_few_moments() {
    let (mut objects, mut ties) = (vec![object("Model", 1, "LimbNode", vec![])], vec![tie(1, 0, "")]);
    // Three surfaces on the same bone, whose shape keys move for ten seconds.
    for id in [100, 200, 300] {
        let corners = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let shape = vec![longs("Indexes", &[1]), reals("Vertices", &[0.0, 0.0, 1.0])];
        objects.extend([
            object("Model", id, "Mesh", vec![]),
            triangle(id + 1, corners, vec![]),
            object("Deformer", id + 2, "BlendShape", vec![]),
            named("Deformer", id + 3, "smile", "BlendShapeChannel", vec![]),
            object("Geometry", id + 4, "Shape", shape),
            object("Deformer", id + 5, "Skin", vec![]),
            cluster(id + 6, &[0, 1, 2], moved(0.0, 0.0, 0.0), moved(0.0, 0.0, 0.0)),
            object("AnimationCurveNode", id + 7, "", vec![]),
        ]);
        ties.push(tie(id, 0, ""));
        ties.extend((0..4).map(|i| tie(id + i + 1, id + i, "")));
        ties.extend([tie(id + 5, id + 1, ""), tie(id + 6, id + 5, ""), tie(1, id + 6, ""), tie(id + 7, 11, "")]);
        ties.extend([tie(id + 7, id + 3, "DeformPercent"), tie(12, id + 7, "d|DeformPercent")]);
    }
    let keys = vec![longs("KeyTime", &[0, 10 * SECOND as i64]), reals("KeyValueFloat", &[0.0, 100.0])];
    objects.extend([object("AnimationStack", 10, "", vec![]), object("AnimationLayer", 11, "", vec![])]);
    objects.push(object("AnimationCurve", 12, "", keys));
    ties.push(tie(11, 10, ""));
    let out = collect(&file(objects, ties), "x", None).unwrap();
    let animation = &out.file.parts.animations[0];
    assert_eq!((animation.channels.len(), out.clips[0].tracks.len()), (3, 1));
    let times = out.file.numbers(animation.samplers[0].input, &[("SCALAR", 1)]).unwrap();
    assert_eq!(times, [0.0, 1.0 / 30.0, 10.0]);
}

#[test]
fn thousands_of_shape_keys_are_too_many() {
    let names: Vec<String> = (0..2000).map(|i| format!("key {i}")).collect();
    let one =
        |n: &'static [(f64, &[i64], &[f64])]| names.iter().map(|name| (name.as_str(), 0.0, n)).collect::<Vec<_>>();
    let (objects, ties) = forms(&one(&[(100.0, &[0], &[1.0, 0.0, 0.0])]), "");
    let out = read(square(vec![], &[]), objects, ties);
    assert_eq!(ways(&out, 0).len(), MOST_KEYS);
    assert!(has_note(out, "too many shape keys"));
}

/// Places on the picture for the corners of the square.
fn layout(kind: &str, reference: &str, places: &[f64], numbers: &[i64]) -> Vec<f32> {
    let mut parts = vec![note("MappingInformationType", kind), note("ReferenceInformationType", reference)];
    parts.push(reals("UV", places));
    if !numbers.is_empty() {
        parts.push(longs("UVIndex", numbers));
    }
    let layer = Record("LayerElementUV", vec![], parts);
    let out = read(square(vec![layer], &[]), vec![], vec![tie(1, 0, ""), tie(2, 1, "")]);
    let part = &out.file.parts.meshes[0].primitives[0];
    out.file.numbers(part.attributes["TEXCOORD_0"], &[("VEC2", 2)]).unwrap()
}

#[test]
fn layouts_can_belong_to_points_or_corners() {
    let four = [0.0, 1.0, 0.25, 1.0, 0.5, 0.5, 0.75, 0.0];
    let six = [0.0, 1.0, 0.25, 1.0, 0.5, 0.5, 0.0, 1.0, 0.5, 0.5, 0.75, 0.0];
    let corners = [0, 1, 2, 0, 2, 3];
    let wanted = [0.0, 0.0, 0.25, 0.0, 0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.75, 1.0];
    for kind in ["ByVertice", "ByVertex"] {
        assert_eq!(layout(kind, "Direct", &four, &[]), wanted);
        assert_eq!(layout(kind, "IndexToDirect", &four, &[0, 1, 2, 3]), wanted);
        // The list of numbers can be missing.
        assert_eq!(layout(kind, "IndexToDirect", &four, &[]), wanted);
    }
    assert_eq!(layout("ByPolygonVertex", "IndexToDirect", &four, &corners), wanted);
    assert_eq!(layout("ByPolygonVertex", "Index", &four, &corners), wanted);
    // The numbers do not count here.
    assert_eq!(layout("ByPolygonVertex", "Direct", &six, &corners), wanted);
}
