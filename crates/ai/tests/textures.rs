//! Tools for flat surfaces and pictures.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::image::Image;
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

fn folder() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ai textures");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn shapes_get_uvs_and_a_picture() {
    let (mut tools, session) = toolbox();
    let shapes = json!({ "objects": [
        { "name": "box", "shape": { "type": "box" }, "color": "red" },
        { "name": "ball", "shape": { "type": "sphere" }, "position": [2, 0, 0] },
        { "name": "group" },
    ]});
    call(&mut tools, "add_objects", shapes);
    let ids: Vec<_> = session.lock().doc().objects().iter().map(|o| o.id).collect();
    let out = call(&mut tools, "unwrap", json!({ "ids": ids[..2], "texture": "checker", "repeat": 2 }));
    let first = &out["objects"][0]["unwrap"];
    assert_eq!((&first["pieces"], &first["overlaps"]), (&json!(6), &json!(0)), "{out}");
    assert_eq!((&first["texture"], &first["repeat"]), (&json!("checker"), &json!(2)));

    // Only what was given changes.
    let out = call(&mut tools, "unwrap", json!({ "ids": [ids[1]], "angle": 40 }));
    assert_eq!(out["objects"][0]["unwrap"]["texture"], "checker", "{out}");
    assert!(out["objects"][0]["unwrap"]["pieces"].as_u64() > Some(5));

    let path = folder().join("green.png");
    let green = Image { width: 4, height: 4, rgba: [0, 200, 0, 255].repeat(16) };
    std::fs::write(&path, green.to_png().unwrap()).unwrap();
    call(&mut tools, "set_texture", json!({ "ids": [ids[0]], "path": path }));
    let details = call(&mut tools, "get_object", json!({ "id": ids[0] }));
    assert_eq!(details["unwrap"]["texture"], "green", "{details}");
    let png = tools.call("render_preview", json!({ "ids": [ids[0]], "views": ["corner"] })).unwrap().png.unwrap();
    let image = Image::from_png(&png).unwrap();
    let middle = ((image.height / 2 * image.width + image.width / 2) * 4) as usize;
    let pixel = &image.rgba[middle..middle + 4];
    assert!(pixel[1] > pixel[0] * 2, "the red box is green now: {pixel:?}");

    // Unity needs the picture next to an FBX file, and nobody was asked about that one.
    let game = folder().join("game");
    if game.exists() {
        std::fs::remove_dir_all(&game).unwrap();
    }
    let model = game.join("box.fbx");
    let export = json!({ "path": model, "ids": [ids[0]], "engine": "unity", "levels": 1 });
    let text = tools.call("export_model", export.clone()).unwrap().text;
    assert!(text.contains(" triangles to ") && text.ends_with("box_green.png"), "{text}");
    let error = tools.call("export_model", export.clone()).unwrap_err();
    assert!(error.contains("box.fbx, ") && error.contains("box_green.png already exist; ask"), "{error}");
    std::fs::remove_file(&model).unwrap();
    std::fs::remove_file(game.join("box_LOD1.fbx")).unwrap();
    let error = tools.call("export_model", export).unwrap_err();
    assert!(error.contains("box_green.png already exists") && !model.exists(), "{error}");

    call(&mut tools, "unwrap", json!({ "ids": [ids[0]], "remove": true }));
    assert!(session.lock().doc().get(ids[0]).unwrap().unwrap.is_none());

    for (name, args) in [
        ("unwrap", json!({ "ids": [ids[2]] })),
        ("unwrap", json!({ "ids": [ids[0]], "angle": 500 })),
        ("unwrap", json!({ "ids": [ids[0]], "repeat": 0 })),
        ("set_texture", json!({ "ids": [ids[0]], "path": "green.png" })),
        ("set_texture", json!({ "ids": [ids[0]], "path": folder().join("missing.png") })),
    ] {
        assert!(tools.call(name, args.clone()).is_err(), "{name} {args}");
    }
}

#[test]
fn shapes_can_be_painted() {
    let (mut tools, session) = toolbox();
    call(
        &mut tools,
        "add_objects",
        json!({ "objects": [{ "name": "box", "shape": { "type": "box" }, "color": "red" }] }),
    );
    let id = session.lock().doc().objects()[0].id;
    let revision = session.lock().revision();
    let strokes = json!([
        { "tool": "fill", "color": "white", "everything": true },
        { "color": "#1428dc", "points": [[-0.3, 0.5, 0.5], [0.3, 0.5, 0.5]], "radius": 0.15 },
        { "tool": "smooth", "points": [[0.3, 0.5, 0.5]], "radius": 0.2, "strength": 0.5 },
        { "tool": "erase", "points": [[0, 0.5, -0.5]], "radius": 0.2, "softness": 0 },
    ]);
    let out = call(&mut tools, "paint", json!({ "id": id, "strokes": strokes, "symmetry": "x" }));
    assert_eq!(out["objects"][0]["unwrap"]["paint"], "in place", "{out}");
    let png = tools.call("render_preview", json!({ "yaw": 0, "pitch": 0 })).unwrap().png.unwrap();
    let image = Image::from_png(&png).unwrap();
    let pixel = image.pixels()[(image.height / 2 * image.width + image.width / 2) as usize];
    assert!(pixel[2] > pixel[0] * 2, "a blue stripe: {pixel:?}");

    call(
        &mut tools,
        "update_objects",
        json!({ "updates": [{ "id": id, "modifiers": [{ "type": "bevel", "width": 0.1 }] }] }),
    );
    let details = call(&mut tools, "get_object", json!({ "id": id }));
    assert_eq!(details["unwrap"]["paint"], "moved to the changed faces", "{details}");
    for _ in 0..2 {
        call(&mut tools, "undo", json!({}));
    }
    assert_eq!(session.lock().revision(), revision, "all strokes are one step");

    for (wrong, text) in [
        (json!([]), "at least one stroke"),
        (json!([{ "points": [[0, 0, 0]], "radius": 1 }]), "need a color"),
        (json!([{ "color": "nothing", "points": [[0, 0, 0]], "radius": 1 }]), "unknown color"),
        (json!([{ "color": "red", "points": [[0, 0, 0]] }]), "radius"),
        (json!([{ "color": "red", "radius": 1 }]), "at least one point"),
        (json!([{ "color": "red", "everything": true }]), "only fill"),
        (json!([{ "color": "red", "radius": 1, "points": vec![[0; 3]; 1001] }]), "up to 1000"),
    ] {
        let error = tools.call("paint", json!({ "id": id, "strokes": wrong })).unwrap_err();
        assert!(error.contains(text), "{error}");
    }
    assert!(session.lock().doc().images().is_empty());
}

#[test]
fn shapes_can_be_baked() {
    let (mut tools, session) = toolbox();
    call(
        &mut tools,
        "add_objects",
        json!({ "objects": [
            { "name": "box", "shape": { "type": "box" }, "color": "red" },
            { "name": "ball", "shape": { "type": "sphere" }, "color": "blue", "position": [1.5, 0, 0] },
        ]}),
    );
    let ids: Vec<_> = session.lock().doc().objects().iter().map(|o| o.id).collect();
    let revision = session.lock().revision();
    let out = call(&mut tools, "bake", json!({ "ids": ids, "size": 512, "name": "toy" }));
    assert!(out["pixels_per_meter"].as_f64() > Some(20.0), "{out}");
    let details = call(&mut tools, "get_object", json!({ "id": out["id"] }));
    assert_eq!((&details["name"], &details["unwrap"]["texture"]), (&json!("toy"), &json!("toy")), "{details}");
    let shown = |session: &SharedSession| {
        let session = session.lock();
        session.doc().objects().iter().filter(|o| o.visible).count()
    };
    assert_eq!(shown(&session), 1);
    call(&mut tools, "undo", json!({}));
    assert_eq!((shown(&session), session.lock().revision()), (2, revision));
    for (wrong, text) in [
        (json!({ "ids": [] }), "no visible"),
        (json!({ "ids": [99] }), "99"),
        (json!({ "ids": ids, "size": 100 }), "512"),
        (json!({ "ids": ids, "strength": 2 }), "strength"),
    ] {
        let error = tools.call("bake", wrong).unwrap_err();
        assert!(error.contains(text), "{error}");
    }
}
