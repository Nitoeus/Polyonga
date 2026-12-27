use polyonga_ai::tools::definitions;
use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::ObjectId;
use polyonga_render::headless;
use serde_json::{Value, json};
use std::path::PathBuf;

fn toolbox() -> (Toolbox, SharedSession) {
    let session = SharedSession::default();
    let renderer = || {
        let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
        runtime.block_on(headless::renderer())
    };
    (Toolbox::new(session.clone(), renderer), session)
}

fn call(tools: &mut Toolbox, name: &str, args: Value) -> Value {
    let out = tools.call(name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
}

fn house() -> Value {
    json!({ "objects": [{
        "name": "House",
        "children": [
            {
                "name": "walls",
                "shape": { "type": "box", "size": [4, 2.5, 3] },
                "color": "wood",
                "cut": [{ "name": "door", "shape": { "type": "box", "size": [0.9, 1.9, 1] }, "position": [0, 0, 1.5] }],
            },
            { "name": "roof", "shape": { "type": "roof", "size": [4.6, 1.6, 3.6] }, "position": [0, 2.5, 0], "color": "#b5533c" },
        ],
    }]})
}

#[test]
fn builds_changes_and_undoes_a_house() {
    let (mut tools, session) = toolbox();
    let catalog = call(&mut tools, "get_catalog", Value::Null);
    assert!(catalog.to_string().contains("nature/tree"));
    call(&mut tools, "add_objects", house());
    let scene = call(&mut tools, "get_scene", json!({})).to_string();
    assert!(scene.contains("walls") && scene.contains("roof"), "{scene}");
    let id = |name: &str| {
        let session = session.lock();
        session.doc().objects().iter().find(|o| o.name == name).map(|o| o.id).unwrap()
    };
    let roof = id("roof");
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": roof, "position": [0, 3, 0], "name": "top" }] }));
    assert_eq!(session.lock().doc().get(roof).unwrap().transform.position.y, 3.0);
    call(&mut tools, "undo", Value::Null);
    assert_eq!(session.lock().doc().get(roof).unwrap().name, "roof");

    let count = session.lock().doc().objects().len();
    call(&mut tools, "add_part", json!({ "part": "nature/tree", "position": [5, 0, 0] }));
    assert!(session.lock().doc().objects().len() > count);
    call(&mut tools, "duplicate_objects", json!({ "ids": [id("House")], "offset": [0, 0, 8] }));
    call(&mut tools, "delete_objects", json!({ "ids": [id("House")] }));
    assert!(session.lock().doc().get(roof).is_none());
}

#[test]
fn edits_meshes_and_palettes() {
    let (mut tools, session) = toolbox();
    call(&mut tools, "add_objects", json!({ "objects": [{ "name": "a", "shape": { "type": "box" } }] }));
    let details = call(&mut tools, "get_object", json!({ "id": 1, "include_mesh": true }));
    assert_eq!(details["vertices"].as_array().unwrap().len(), 8);
    let ops = json!([{ "op": "extrude_faces", "faces": [0], "distance": 0.5 }, { "op": "inset_faces", "faces": [0], "amount": 0.2 }]);
    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": ops }));
    let details = call(&mut tools, "get_object", json!({ "id": 1, "include_mesh": true }));
    assert_eq!(details["vertices"].as_array().unwrap().len(), 16);
    let wrong = json!({ "id": 1, "ops": [{ "op": "extrude_faces", "faces": [99], "distance": 1 }] });
    assert!(tools.call("edit_mesh", wrong).is_err());

    call(&mut tools, "set_palette", json!({ "swatches": [{ "name": "white", "color": "#112233" }] }));
    let session = session.lock();
    let palette = &session.doc().palette;
    assert_eq!(palette.get(palette.find("white").unwrap()).color.hex(), "#112233");
}

#[test]
fn explains_mistakes() {
    let (mut tools, session) = toolbox();
    for (name, args) in [
        ("fly", json!({})),
        ("add_objects", json!({ "objects": [{ "shape": { "type": "dragon" } }] })),
        ("add_objects", json!({ "objects": [{ "shape": { "type": "box" }, "color": "no such color" }] })),
        ("add_part", json!({ "part": "nature/dragon" })),
        ("get_object", json!({ "id": 12 })),
        ("update_objects", json!({ "updates": [{ "id": 1, "colour": "red" }] })),
        ("save_project", json!({ "path": "relative.polyonga" })),
        ("render_preview", json!({})),
        ("undo", json!({})),
    ] {
        let error = tools.call(name, args).expect_err(name);
        assert!(error.len() > 8, "{name}: {error}");
    }
    assert!(session.lock().doc().is_empty(), "failed calls change nothing");
}

#[test]
fn renders_and_writes_files() {
    let (mut tools, session) = toolbox();
    call(&mut tools, "add_objects", house());
    let preview = tools.call("render_preview", json!({ "yaw": 30, "pitch": 25 })).unwrap();
    let png = preview.png.expect("an image");
    assert!(png.starts_with(b"\x89PNG"));

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ai-tools");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    let (project, model) = (dir.join("house.polyonga"), dir.join("house.glb"));
    call(&mut tools, "save_project", json!({ "path": project }));
    call(&mut tools, "export_model", json!({ "path": model }));
    assert!(std::fs::read(&model).unwrap().starts_with(b"glTF"));
    assert!(tools.call("export_model", json!({ "path": model })).is_err(), "asks before replacing a file");
    call(&mut tools, "delete_objects", json!({ "ids": [ObjectId(1)] }));
    assert!(tools.call("open_project", json!({ "path": project })).is_err(), "keeps unsaved changes");
    call(&mut tools, "open_project", json!({ "path": project, "discard_changes": true }));
    assert!(!session.lock().doc().is_empty());
}

#[test]
fn schemas_are_complete() {
    let (mut tools, _) = toolbox();
    for def in definitions() {
        assert_eq!(def.input["type"], "object", "{}", def.name);
        assert!(def.description.len() > 15, "{}", def.name);
        // Every offered tool exists; most of them complain about the missing arguments.
        if let Err(e) = tools.call(def.name, json!({})) {
            assert!(!e.contains("unknown tool"), "{e}");
        }
    }
}

#[test]
fn cuts_take_the_color_of_the_shape() {
    let (mut tools, session) = toolbox();
    call(&mut tools, "add_objects", house());
    let session = session.lock();
    let colors = |name: &str| session.doc().objects().iter().find(|o| o.name == name).unwrap().colors.clone();
    assert_eq!(colors("door")[0], colors("walls")[0]);
}
