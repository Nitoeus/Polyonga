//! Projects and kits of older versions open and look the same.

use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::library::Library;
use polyonga_core::{Document, Evaluator, Object, ObjectId, ObjectModifier, project};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Mesh that version 1.2.0 made of an object.
#[derive(Deserialize)]
struct Expected {
    id: ObjectId,
    positions: Vec<[f32; 3]>,
    faces: Vec<Vec<u32>>,
    swatches: Vec<u16>,
}

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/v1").join(name)
}

fn bevels(doc: &Document) -> Vec<(u32, bool)> {
    let modifiers = doc.objects().iter().flat_map(|o| &o.modifiers);
    modifiers
        .filter_map(|m| match m {
            ObjectModifier::Geometry(Modifier::Bevel { rounds, classic, .. }) => Some((*rounds, *classic)),
            _ => None,
        })
        .collect()
}

#[test]
fn projects_of_version_1_look_the_same() {
    for name in ["bevels", "mixed", "parts"] {
        let doc = project::load(&data(&format!("{name}.polyonga"))).unwrap();
        // A project that was saved again must not change either.
        let again = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
        assert_eq!(again.objects(), doc.objects());
        let text = std::fs::read_to_string(data(&format!("{name}.meshes.json"))).unwrap();
        let expected: Vec<Expected> = serde_json::from_str(&text).unwrap();
        assert_eq!(expected.len(), doc.objects().iter().filter(|o| !o.is_group()).count());
        let mut evaluator = Evaluator::default();
        for expected in expected {
            let made = evaluator.object(&again, expected.id);
            let label = format!("{name}: object {}", expected.id.0);
            assert_eq!(made.swatches, expected.swatches, "{label}");
            assert!(made.normals.is_none(), "{label} stays flat");
            assert_eq!(made.mesh.positions.len(), expected.positions.len(), "{label}");
            assert!(made.mesh.faces.iter().map(|f| &f.verts).eq(&expected.faces), "{label}");
            for (a, b) in made.mesh.positions.iter().zip(&expected.positions) {
                assert!(a.distance((*b).into()) < 5e-5, "{label}: {a} instead of {b:?}");
            }
        }
    }
}

#[test]
fn only_old_bevels_stay_classic() {
    let doc = project::load(&data("bevels.polyonga")).unwrap();
    assert!(!bevels(&doc).is_empty() && bevels(&doc).iter().all(|b| b.1));
    let mut doc = Document::default();
    let mut object = Object::new("new", None);
    object.modifiers = vec![ObjectModifier::Geometry(Modifier::Bevel { width: 0.1, rounds: 5, classic: false })];
    doc.add(object).unwrap();
    let text = project::to_json(&doc).unwrap();
    assert!(text.contains("\"version\":2") && !text.contains("classic"));
    assert_eq!(bevels(&project::from_json(&text).unwrap()), [(5, false)]);
}

#[test]
fn kits_know_their_version() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("core-kit-versions");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let kit = |id: &str, version: &str| {
        let text = format!(
            r#"{{ "id": "{id}", {version} "name": {{ "en": "x", "tr": "x" }}, "parts": [{{ "id": "p",
            "name": {{ "en": "p", "tr": "p" }}, "objects": [{{ "name": "g", "children": [{{ "name": "a",
            "shape": {{ "type": "box" }}, "modifiers": [{{ "type": "bevel", "width": 0.1, "rounds": 2 }}] }}] }}] }}] }}"#
        );
        std::fs::write(dir.join(format!("{id}.json")), text).unwrap();
    };
    kit("old", "");
    kit("new", "\"version\": 2,");
    kit("future", "\"version\": 99,");
    let library = Library::load_from(dir);
    let is_classic = |key: &str| {
        let mut doc = Document::default();
        doc.add_part(library.find(key).unwrap(), Default::default(), Default::default()).unwrap();
        bevels(&doc)[0].1
    };
    assert!(is_classic("old/p"));
    assert!(!is_classic("new/p"));
    assert!(!is_classic("furniture/bed"), "built-in parts use the new bevel");
    assert!(library.warnings.len() == 1 && library.warnings[0].contains("newer version"), "{:?}", library.warnings);
}

#[test]
fn copies_remember_their_project() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("copy.polyonga");
    let doc = Document::default();
    project::save_copy(&doc, Some(Path::new("C:/models/castle.polyonga")), &path).unwrap();
    assert_eq!(project::load_copy(&path).unwrap().1.unwrap(), Path::new("C:/models/castle.polyonga"));
    project::save(&doc, &path).unwrap();
    assert_eq!(project::load_copy(&path).unwrap().1, None);
}

#[test]
fn smooth_shading_is_saved() {
    let mut doc = Document::default();
    let mut object = Object::new("flat", Some(Shape::Sphere(Default::default())));
    let flat = doc.add(object.clone()).unwrap();
    assert!(!project::to_json(&doc).unwrap().contains("smooth"), "flat objects stay as they were");
    object.smooth = 35.0;
    let smooth = doc.add(object).unwrap();
    let mut again = project::from_json(&project::to_json(&doc).unwrap()).unwrap();
    assert_eq!(again.objects(), doc.objects());
    let mut evaluator = Evaluator::default();
    assert!(evaluator.object(&again, flat).normals.is_none());
    assert!(evaluator.object(&again, smooth).normals.is_some());
    // Parts keep it as well.
    let spec = again.to_spec(smooth, &mut evaluator).unwrap();
    let copy = again.add_spec(&spec, None).unwrap();
    assert_eq!(again.get(copy).unwrap().smooth, 35.0);
    let broken = project::to_json(&doc).unwrap().replace("\"smooth\":35.0", "\"smooth\":-4.0");
    assert!(project::from_json(&broken).unwrap_err().contains("smooth angle"));
}
