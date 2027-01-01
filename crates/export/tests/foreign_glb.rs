//! GLB files of other programs, complete and broken ones.

mod common;

use common::builder::Builder;
use common::models::{person, shown};
use glam::{Mat4, Quat, Vec3, vec3};
use polyonga_core::image::Image;
use polyonga_core::{Document, Easing, Evaluator, Pattern, Stance, Unwrap};
use polyonga_export::{Imported, Options, Selection, glb, glb_import};
use serde_json::{Value, json};

fn read(file: &Builder) -> Imported {
    glb_import::read(&file.bytes(), "model").unwrap()
}

fn corners(doc: &Document) -> Vec<[f32; 2]> {
    let scene = Evaluator::default().scene(doc);
    scene[0].mesh.uvs.as_ref().unwrap().corners().iter().map(|c| c.to_array()).collect()
}

fn note(model: &Imported, part: &str) -> bool {
    model.notes.iter().any(|n| n.contains(part))
}

fn png() -> Vec<u8> {
    let mut image = Image::new(2, 2);
    image.rgba = vec![200, 100, 50, 255, 0, 0, 0, 128, 255, 255, 255, 255, 10, 20, 30, 255];
    image.to_png().unwrap()
}

#[test]
fn materials_become_colors() {
    let file = Builder::square().material(json!({
        "name": "amber", "alphaMode": "BLEND", "emissiveFactor": [0.5, 0.25, 0.0],
        "pbrMetallicRoughness": { "baseColorFactor": [1.0, 0.5, 0.0, 0.25], "metallicFactor": 0.2, "roughnessFactor": 0.7 },
        "extensions": { "KHR_materials_emissive_strength": { "emissiveStrength": 4.0 } }
    }));
    let model = read(&file);
    let object = &model.doc.objects()[0];
    let color = &model.doc.palette.swatches[usize::from(object.colors[0])];
    assert_eq!((color.name.as_str(), color.color.hex().as_str()), ("amber", "#ffbc00"));
    assert_eq!((color.metallic, color.roughness, color.opacity, color.emissive), (0.2, 0.7, 0.25, 2.0));
    assert_eq!(object.name, "square");
    assert!(model.notes.is_empty(), "{:?}", model.notes);
}

#[test]
fn pictures_are_read_or_wait() {
    let model = read(&Builder::square().picture(&png()));
    let object = &model.doc.objects()[0];
    assert!(matches!(object.texture.unwrap().pattern, Pattern::Image(_)));
    // Solid materials ignore how clear a picture is.
    assert!(model.doc.images()[0].image.is_opaque());
    let wanted = corners(&model.doc);
    // The two triangles became one face again.
    assert_eq!(wanted.len(), 4);

    let photos = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name("core").join("tests/data");
    let model = read(&Builder::square().picture(&std::fs::read(photos.join("turned.jpg")).unwrap()));
    assert_eq!((model.doc.images()[0].image.size(), model.notes.len()), ([60, 40], 0));

    let model = read(&Builder::square().picture(&[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]));
    let id = model.doc.objects()[0].id;
    assert!(note(&model, "could not be read"));
    assert_eq!(model.doc.objects()[0].texture, None);
    assert_eq!(model.doc.own_picture(id), None);
    // The same picture as PNG fits later.
    let mut doc = model.doc;
    let picture = doc.add_image("photo", Image::from_png(&png()).unwrap());
    doc.set_texture(id, Some(polyonga_core::Texture::new(Pattern::Image(picture)))).unwrap();
    assert_eq!(corners(&doc), wanted);

    let model = read(&Builder::square().picture(b"nothing that is known"));
    assert!(note(&model, "could not be read"));
}

#[test]
fn moved_pictures_repeat_and_can_be_painted() {
    let mut file = Builder::square().picture(&png());
    file.json["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"] =
        json!({ "KHR_texture_transform": { "offset": [5.25, -2.0], "scale": [2.0, 0.5] } });
    let model = read(&file);
    let found = corners(&model.doc);
    let ends =
        |i: usize| found.iter().map(|c| c[i]).fold((f32::MAX, f32::MIN), |(low, high), n| (low.min(n), high.max(n)));
    assert_eq!((ends(0), ends(1)), ((0.25, 2.25), (0.0, 0.5)));
    // Paint needs its own pixels everywhere, so the picture moves to a new layout.
    let (mut doc, mut evaluator) = (model.doc, Evaluator::default());
    let id = doc.objects()[0].id;
    doc.begin_paint(id, Unwrap::default(), &mut evaluator).unwrap();
    let again = corners(&doc);
    assert!(again.iter().flatten().all(|n| (0.0..=1.0).contains(n)), "{again:?}");
    let image = &doc.image(doc.own_picture(id).unwrap()).unwrap().image;
    // The lower half of the picture was never seen.
    let has =
        |color: [u8; 3]| image.rgba.chunks(4).any(|p| (0..3).all(|i| p[i].abs_diff(color[i]) < 30) && p[3] == 255);
    assert!(has([200, 100, 50]) && has([0, 0, 0]) && !has([255, 255, 255]));
}

/// Two bones like Blender writes them: turned at rest, below an object with another size.
fn arm() -> Builder {
    let mut file = Builder::new();
    let points = [Vec3::ZERO, Vec3::X, vec3(1.0, 2.0, 0.0), vec3(0.0, 2.0, 0.0)];
    let position = file.points(&points);
    let joints = file.shorts("VEC4", &[0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]);
    let weights = file.floats("VEC4", &[1.0, 0.0, 0.0, 0.0].repeat(4));
    let indices = file.shorts("SCALAR", &[0, 1, 2, 0, 2, 3]);
    file.add(
        "meshes",
        json!({ "primitives": [{ "indices": indices,
            "attributes": { "POSITION": position, "JOINTS_0": joints, "WEIGHTS_0": weights } }] }),
    );
    let turn = Quat::from_rotation_z(1.2);
    let lower = Mat4::from_quat(turn);
    let upper =
        lower * Mat4::from_rotation_translation(Quat::from_rotation_x(0.7), lower.inverse().transform_vector3(Vec3::Y));
    let back = file.matrices(&[lower.inverse(), upper.inverse()]);
    let (_, upper_turn, upper_place) = (lower.inverse() * upper).to_scale_rotation_translation();
    file.add("nodes", json!({ "name": "armature", "scale": [0.5, 0.5, 0.5], "children": [1, 3] }));
    file.add("nodes", json!({ "name": "lower", "rotation": turn.to_array(), "children": [2] }));
    file.add(
        "nodes",
        json!({ "name": "upper", "rotation": upper_turn.to_array(), "translation": upper_place.to_array() }),
    );
    file.add("nodes", json!({ "name": "skin", "mesh": 0, "skin": 0 }));
    file.add("skins", json!({ "joints": [1, 2], "inverseBindMatrices": back }));
    file
}

#[test]
fn turned_bones_bend_at_the_right_place() {
    let mut file = arm();
    // The upper bone turns by 90 degrees around the depth of the world and jumps back.
    let rest: Vec<f32> = serde_json::from_value(file.json["nodes"][2]["rotation"].clone()).unwrap();
    let rest = Quat::from_slice(&rest);
    let above = Quat::from_rotation_z(1.2);
    let bent = above.inverse() * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) * above * rest;
    let times = file.floats("SCALAR", &[1.0, 1.5, 2.0]);
    let turns = file.floats("VEC4", &[rest.to_array(), bent.to_array(), rest.to_array()].concat());
    file.add(
        "animations",
        json!({ "name": "bend", "samplers": [{ "input": times, "output": turns, "interpolation": "STEP" }],
            "channels": [{ "sampler": 0, "target": { "node": 2, "path": "rotation" } }] }),
    );
    let model = read(&file);
    assert!(model.notes.is_empty(), "{:?}", model.notes);
    let doc = &model.doc;
    assert_eq!(doc.objects().len(), 1);
    let rig = doc.objects()[0].rig.as_ref().unwrap();
    assert_eq!(rig.bones().iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["lower", "upper"]);
    let ends = |stance: Stance| {
        let mut points: Vec<_> =
            shown(doc, stance).into_iter().flatten().map(|p| (p * 100.0).round().as_ivec3()).collect();
        points.sort_by_key(|p| p.to_array());
        points.dedup();
        points.iter().map(|p| p.to_array()).collect::<Vec<_>>()
    };
    assert_eq!(ends(Stance::Own), [[0, 0, 0], [0, 100, 0], [50, 0, 0], [50, 100, 0]]);
    let clip = rig.clip("bend").unwrap();
    assert_eq!((clip.length, clip.loops), (clip.rate, true));
    let keys: Vec<_> = clip.tracks().iter().flat_map(|t| t.keys()).map(|k| (k.frame, k.easing)).collect();
    assert!(keys.iter().any(|k| *k == (clip.rate / 2, Easing::Hold)), "{keys:?}");
    // Points at the upper bone turn around its head, 0.5 above the ground.
    let half = std::sync::Arc::new(rig.at_frame(clip, (clip.rate / 2) as f32));
    assert_eq!(ends(Stance::As(half)), [[-50, 50, 0], [-50, 100, 0], [0, 0, 0], [50, 0, 0]]);
}

type Change = fn(&mut Value);

#[test]
fn broken_files_are_refused() {
    let changes: [(&str, Change); 14] = [
        ("damaged", |j| j["nodes"][0]["children"] = json!([0])),
        ("damaged", |j| j["nodes"][0]["children"] = json!([9])),
        ("damaged", |j| j["nodes"][0]["mesh"] = json!(9)),
        ("damaged", |j| j["scenes"][0]["nodes"] = json!([9])),
        ("damaged", |j| j["accessors"][0]["count"] = json!(100_000)),
        ("damaged", |j| j["accessors"][0]["count"] = json!(2)),
        ("damaged", |j| j["accessors"][0]["byteOffset"] = json!(u64::MAX)),
        ("damaged", |j| j["bufferViews"][0]["byteStride"] = json!(u64::MAX)),
        ("damaged", |j| j["bufferViews"][0]["byteLength"] = json!(u64::MAX)),
        ("damaged", |j| j["nodes"][0]["translation"] = json!([1e39, 0, 0])),
        ("damaged", |j| j["meshes"][0]["primitives"][0]["material"] = json!(3)),
        ("more than", |j| j["accessors"][2]["count"] = json!(u64::MAX)),
        ("compressed", |j| j["extensionsRequired"] = json!(["KHR_draco_mesh_compression"])),
        ("other files", |j| j["bufferViews"][0]["buffer"] = json!(1)),
    ];
    for (i, (problem, change)) in changes.into_iter().enumerate() {
        let mut file = Builder::square();
        change(&mut file.json);
        let error = glb_import::read(&file.bytes(), "x").unwrap_err();
        assert!(error.contains(problem), "{i}: {error}");
    }
    let mut file = Builder::square();
    file.bin[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(glb_import::read(&file.bytes(), "x").unwrap_err().contains("damaged"));
    assert!(glb_import::read(b"solid cube", "x").unwrap_err().contains("not a GLB file"));
    let mut skinless = arm();
    skinless.json["skins"][0]["joints"] = json!([1, 77]);
    assert!(glb_import::read(&skinless.bytes(), "x").unwrap_err().contains("damaged"));
}

#[test]
fn deep_trees_have_a_limit() {
    let deep = |levels: usize| {
        let mut file = Builder::square();
        let last = file.json["nodes"][0].take();
        file.json["nodes"] = (1..levels).map(|i| json!({ "children": [i] })).chain([last]).collect();
        glb_import::read(&file.bytes(), "x")
    };
    assert_eq!(deep(300).unwrap().doc.objects().len(), 300);
    assert!(deep(20_000).unwrap_err().contains("inside of each other"));
}

/// Whatever is wrong in a file, reading it ends with a model or an error.
#[test]
fn damaged_bytes_never_crash() {
    let (doc, _) = person(Vec3::ONE);
    let options = Options { skeleton: true, ..Options::default() };
    let good = glb::encode(&doc, &Selection::new(&doc, None).unwrap(), options).unwrap();
    let files = [arm().bytes(), Builder::square().picture(&png()).bytes(), good];
    let mut random = 7_u32;
    let mut next = |below: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as usize % below
    };
    for (file, rounds) in files.iter().zip([1500, 1500, 60]) {
        for round in 0..rounds {
            let mut bytes = file.clone();
            if round % 5 == 0 {
                bytes.truncate(next(bytes.len()));
            }
            // Most of the time the description is hit, digits by other digits.
            for _ in 0..=next(3) {
                let at = next(if round % 2 == 0 { bytes.len().max(1) } else { bytes.len().clamp(1, 3000) });
                let Some(byte) = bytes.get_mut(at) else { continue };
                *byte = if byte.is_ascii_digit() { b'0' + next(10) as u8 } else { next(256) as u8 };
            }
            if let Ok(mut model) = glb_import::read(&bytes, "x") {
                model.doc.validate().unwrap();
                Evaluator::default().scene(&model.doc);
            }
        }
    }
}

#[test]
fn movements_that_are_listed_again_count_once() {
    let mut file = arm();
    let count = 200_000;
    let times = file.floats("SCALAR", &(0..count).map(|i| i as f32 / count as f32).collect::<Vec<_>>());
    let places = file.floats("VEC3", &vec![0.0; count * 3]);
    let channel = json!({ "sampler": 0, "target": { "node": 2, "path": "translation" } });
    file.add(
        "animations",
        json!({ "name": "again", "samplers": [{ "input": times, "output": places }], "channels": vec![channel; 5_000] }),
    );
    let start = std::time::Instant::now();
    let model = read(&file);
    assert!(model.doc.objects()[0].rig.as_ref().unwrap().clip("again").is_some());
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
