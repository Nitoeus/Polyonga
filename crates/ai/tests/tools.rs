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
    assert!(catalog["parts"]["kits"]["nature"].as_array().unwrap().contains(&json!("tree")));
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

    call(&mut tools, "undo", json!({ "redo": true }));
    assert_eq!(session.lock().doc().get(roof).unwrap().name, "top");
    assert!(tools.call("undo", json!({ "redo": true })).is_err(), "there is nothing to redo");
    call(&mut tools, "undo", json!({}));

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
    assert_eq!(details["made_from"], "box");
    let corners = &details["faces"][0]["verts"];
    let ops = json!([
        { "op": "bevel_edges", "edges": [[corners[0], corners[1]]], "width": 0.05, "rounds": 2 },
        { "op": "cut", "points": [{ "vert": 0 }, { "vert": 99 }] },
    ]);
    // One wrong operation takes back the others.
    assert!(tools.call("edit_mesh", json!({ "id": 1, "ops": ops })).is_err());
    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": [ops[0]] }));
    assert!(tools.call("edit_mesh", json!({ "id": 1, "apply_modifiers": true, "back_to_shape": true })).is_err());
    call(&mut tools, "edit_mesh", json!({ "id": 1, "back_to_shape": true }));
    assert_eq!(call(&mut tools, "get_object", json!({ "id": 1 }))["shape"]["type"], "box");
    let wrong = json!({ "id": 1, "ops": [{ "op": "extrude_faces", "faces": [99], "distance": 1 }] });
    assert!(tools.call("edit_mesh", wrong).is_err());

    call(&mut tools, "set_palette", json!({ "swatches": [{ "name": "white", "color": "#112233" }] }));
    let session = session.lock();
    let palette = &session.doc().palette;
    assert_eq!(palette.get(palette.find("white").unwrap()).color.hex(), "#112233");
}

#[test]
fn arranges_measures_and_keeps_both_sides_equal() {
    let (mut tools, session) = toolbox();
    let shape = json!({ "type": "box", "size": [1, 1, 1] });
    let objects: Vec<_> = [0.0, 1.5, 5.0]
        .iter()
        .enumerate()
        .map(|(i, x)| json!({ "name": format!("b{i}"), "shape": shape, "position": [x, i, 0] }))
        .collect();
    call(&mut tools, "add_objects", json!({ "objects": objects }));
    call(&mut tools, "arrange_objects", json!({ "ids": [1, 2, 3], "axis": "y", "to": "start" }));
    call(&mut tools, "arrange_objects", json!({ "ids": [1, 2, 3], "axis": "x", "to": "distribute" }));
    // Mirrored in place, and every object on the ground on its own.
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": 2, "position": [2.5, -4, 0] }] }));
    call(&mut tools, "arrange_objects", json!({ "ids": [1, 2, 3], "to": "ground" }));
    call(&mut tools, "arrange_objects", json!({ "ids": [1, 2, 3], "axis": "x", "to": "flip" }));
    let places = |id| session.lock().doc().get(ObjectId(id)).unwrap().transform.position.to_array();
    assert_eq!([places(1), places(2), places(3)], [[5.0, 0.0, 0.0], [2.5, 0.0, 0.0], [0.0; 3]]);
    call(&mut tools, "undo", json!({}));
    let middle = session.lock().doc().get(ObjectId(2)).unwrap().transform.position;
    assert_eq!(middle.to_array(), [2.5, 0.0, 0.0]);
    let between = call(&mut tools, "measure", json!({ "ids": [1, 2] }));
    assert_eq!(between["gap"][0], 1.5);
    let corner = call(&mut tools, "measure", json!({ "points": [[1, 0, 0], [0, 0, 0], [0, 2, 0]] }));
    assert_eq!((corner["angle"].as_f64(), corner["distances"][1].as_f64()), (Some(90.0), Some(2.0)));
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": 3, "size": [2, 0.5, 1] }] }));
    assert_eq!(call(&mut tools, "get_object", json!({ "id": 3 }))["size"], json!([2, 0.5, 1]));

    let lift = json!([{ "op": "move_verts", "verts": [0], "offset": [0, -0.5, 0] }]);
    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": lift, "symmetry": "x" }));
    let details = call(&mut tools, "get_object", json!({ "id": 1, "include_mesh": true }));
    let low = details["vertices"].as_array().unwrap().iter().filter(|v| v[1].as_f64() < Some(-0.4)).count();
    assert_eq!(low, 2, "the counterpart follows");
    let one_side =
        json!([{ "op": "move_verts", "verts": [0], "offset": [0, 0, 1] }, { "op": "mirror_half", "axis": "x" }]);
    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": one_side }));
    for (name, args) in [
        ("arrange_objects", json!({ "ids": [1], "axis": "x", "to": "end" })),
        ("arrange_objects", json!({ "ids": [1, 77], "axis": "x", "to": "end" })),
        ("arrange_objects", json!({ "ids": [1, 2], "to": "flip" })),
        ("measure", json!({ "points": [[0, 0, 0]] })),
        ("update_objects", json!({ "updates": [{ "id": 1, "size": [-1, 1, 1] }] })),
    ] {
        assert!(tools.call(name, args).is_err(), "{name}");
    }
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
    // The files for far away count as well.
    let (game, far) = (dir.join("game.glb"), dir.join("game_LOD1.glb"));
    let args = json!({ "path": game, "engine": "unity", "levels": 1 });
    let text = tools.call("export_model", args.clone()).unwrap().text;
    assert!(text.contains(" collision shapes to ") && text.contains("game_LOD1.glb"), "{text}");
    std::fs::remove_file(&game).unwrap();
    assert!(far.exists() && tools.call("export_model", args).is_err());
    assert!(tools.call("export_model", json!({ "path": game, "engine": "other" })).is_err());
    let args = json!({ "path": dir.join("game.fbx"), "engine": "unreal", "levels": 1 });
    let text = tools.call("export_model", args).unwrap().text;
    assert!(text.contains(" collision shapes to ") && text.contains("game_LOD1.fbx"), "{text}");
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

#[test]
fn answers_are_short_and_name_every_shape() {
    let (mut tools, _) = toolbox();
    let catalog = tools.call("get_catalog", Value::Null).unwrap().text;
    let long: Vec<&str> = catalog
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter(|n| n.split_once('.').is_some_and(|(_, decimals)| decimals.len() > 6))
        .collect();
    assert!(long.is_empty(), "{long:?}");
    let catalog: Value = serde_json::from_str(&catalog).unwrap();
    let shapes = catalog["shapes"].as_object().unwrap();
    assert!(shapes.contains_key("cone") && shapes.contains_key("cylinder"));
    let slots = catalog["color_slots"].as_object().unwrap().values();
    assert_eq!(slots.map(|names| names.as_array().unwrap().len()).sum::<usize>(), shapes.len());
}

#[test]
fn reports_triangles_and_checks_models() {
    let (mut tools, session) = toolbox();
    let bevel = json!([{ "type": "bevel", "width": 0.1, "rounds": 5 }]);
    let added = call(
        &mut tools,
        "add_objects",
        json!({ "objects": [{ "name": "g", "children": [
            { "name": "a", "shape": { "type": "box" } },
            { "name": "b", "shape": { "type": "box" }, "modifiers": bevel },
        ] }] }),
    );
    assert_eq!(added["objects"][0]["triangles"], 12 + 332);
    let checked = call(&mut tools, "check_mesh", json!({}));
    assert_eq!(checked, json!({ "checked": 2, "triangles": 344, "problems": [] }));

    call(&mut tools, "edit_mesh", json!({ "id": 2, "ops": [{ "op": "delete_faces", "faces": [0] }] }));
    let checked = call(&mut tools, "check_mesh", json!({ "ids": [1] }));
    assert_eq!(checked["problems"], json!([{ "id": 2, "holes": 1 }]));
    let revision = session.lock().revision();
    let repaired = call(&mut tools, "check_mesh", json!({ "repair": true }));
    assert_eq!(repaired, json!({ "checked": 2, "triangles": 344, "problems": [], "repaired": [2] }));
    assert!(session.lock().can_undo_to(revision));
    assert!(tools.call("check_mesh", json!({ "ids": [99] })).is_err());

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ai-count.glb");
    let text = call(&mut tools, "export_model", json!({ "path": path, "overwrite": true }));
    assert!(text.as_str().unwrap().contains("344 triangles"), "{text}");
}

#[test]
fn smooth_shading_can_be_set() {
    let (mut tools, session) = toolbox();
    let objects = json!([{ "name": "a", "shape": { "type": "rounded_box", "radius": 0.2, "rounds": 4 } },
        { "name": "b", "shape": { "type": "cylinder" }, "smooth": 40 }, { "name": "c", "shape": { "type": "sphere" } }]);
    call(&mut tools, "add_objects", json!({ "objects": objects }));
    let smooth = || session.lock().doc().objects().iter().map(|o| o.smooth).collect::<Vec<_>>();
    assert_eq!(smooth(), [50.0, 40.0, 0.0]);
    let id = session.lock().doc().objects()[2].id;
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": id, "smooth": 60 }] }));
    assert_eq!(call(&mut tools, "get_object", json!({ "id": id }))["smooth"], 60.0);
}

#[test]
fn sculpts_and_blends() {
    let (mut tools, session) = toolbox();
    let ball = json!({ "type": "sphere", "radius": 0.5 });
    let join = json!([{ "name": "head", "shape": ball, "position": [0, 0.7, 0], "blend": 0.2 }]);
    call(&mut tools, "add_objects", json!({ "objects": [{ "name": "body", "shape": ball, "join": join }] }));
    call(&mut tools, "boolean", json!({ "target": 1, "operand": 2, "op": "union", "blend": 0.3 }));
    assert_eq!(session.lock().doc().get(ObjectId(1)).unwrap().modifiers.len(), 1);
    let strokes = json!([
        { "brush": "inflate", "points": [[0.3, 0.5, 0.4], [0.4, 0.6, 0.2]], "radius": 0.2 },
        { "brush": "grab", "points": [[0, 2, 0]], "radius": 0.3, "strength": 1, "offset": [0, 0.4, 0] },
    ]);
    call(&mut tools, "sculpt", json!({ "id": 1, "detail": 0.05, "strokes": strokes, "symmetry": "x" }));
    let report = call(&mut tools, "check_mesh", json!({}));
    assert!(!report.to_string().contains("holes\":1"), "{report}");
    {
        let session = session.lock();
        let bounds = session.doc().plain_mesh(ObjectId(1)).unwrap().bounds();
        assert!(bounds.max.y > 1.95 && (bounds.max.x + bounds.min.x).abs() < 0.01, "{bounds:?}");
    }
    call(&mut tools, "undo", Value::Null);
    assert!(session.lock().doc().plain_mesh(ObjectId(1)).is_none(), "one call is one step");
    assert!(tools.call("sculpt", json!({ "id": 1 })).is_err());
}

#[test]
fn makes_glass_and_saves_pictures() {
    let (mut tools, session) = toolbox();
    call(
        &mut tools,
        "add_objects",
        json!({ "objects": [{ "name": "pane", "shape": { "type": "box" }, "color": "#88ccee" }] }),
    );
    call(&mut tools, "set_palette", json!({ "swatches": [{ "name": "#88ccee", "finish": "glass", "opacity": 0.5 }] }));
    let index = session.lock().doc().objects()[0].colors[0];
    let swatch = session.lock().doc().palette.get(index).clone();
    assert_eq!((swatch.opacity, swatch.roughness), (0.5, 0.1));
    let day = tools.call("render_preview", json!({})).unwrap().png;
    assert_ne!(tools.call("render_preview", json!({ "light": "night" })).unwrap().png, day);

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("picture-{}.png", std::process::id()));
    let mut save = |more: Value| {
        let mut args = json!({ "path": path, "size": 48, "overwrite": true });
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        tools.call("save_picture", args).map(|_| std::fs::read(&path).unwrap())
    };
    let width = |png: &[u8]| u32::from_be_bytes(png[16..20].try_into().unwrap());
    assert_eq!(width(&save(json!({})).unwrap()), 48);
    assert_eq!(width(&save(json!({ "directions": 4, "light": "sunset" })).unwrap()), 4 * 48);
    let turning = save(json!({ "turn_seconds": 1.0 })).unwrap();
    assert_eq!(turning.windows(4).filter(|w| *w == b"fcTL").count(), 24);
    assert!(save(json!({ "directions": 4, "turn_seconds": 1.0 })).is_err());
    assert!(save(json!({ "size": 9000 })).is_err());
    assert!(save(json!({ "overwrite": false })).is_err());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn linked_copies_change_together() {
    let (mut tools, session) = toolbox();
    let made = call(&mut tools, "add_objects", house());
    let house = made["objects"][0]["id"].as_u64().unwrap();
    let copies = call(&mut tools, "duplicate_objects", json!({ "ids": [house], "offset": [6, 0, 0], "linked": true }));
    let copy = copies["objects"][0]["id"].as_u64().unwrap();
    assert_eq!(call(&mut tools, "get_object", json!({ "id": copy }))["linked"], json!([house, copy]));
    // The second one is changed, and the first one follows.
    let walls = call(&mut tools, "get_object", json!({ "id": copy }))["children"][0].clone();
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": walls, "smooth": 25 }] }));
    let smooth = |session: &SharedSession| {
        let session = session.lock();
        session.doc().objects().iter().filter(|o| o.name == "walls" && o.smooth == 25.0).count()
    };
    assert_eq!(smooth(&session), 2);
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": copy, "linked": false }] }));
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": walls, "smooth": 0 }] }));
    assert_eq!(smooth(&session), 1);
}

#[test]
fn a_row_follows_a_line() {
    let (mut tools, _) = toolbox();
    let post = json!({ "name": "post", "shape": { "type": "box", "size": [0.2, 1, 0.2] } });
    let post = call(&mut tools, "add_objects", json!({ "objects": [post] }))["objects"][0]["id"].clone();
    let points = json!([[0, 0, 0], [6, 0, 0]]);
    let row = call(&mut tools, "scatter", json!({ "ids": [post], "along": points, "spacing": 2 }));
    let group = row["objects"][0]["id"].clone();
    let scene = call(&mut tools, "get_object", json!({ "id": group }));
    assert!(scene.to_string().contains("row"), "{scene}");
    let error = tools.call("scatter", json!({ "ids": [post], "along": [[0, 0, 0]] })).unwrap_err();
    assert!(error.contains("two places"), "{error}");
    assert!(tools.call("scatter", json!({ "ids": [99], "along": points })).is_err());
    let mixed = tools.call("scatter", json!({ "ids": [post], "along": points, "count": 3 })).unwrap_err();
    assert!(mixed.contains("spacing"), "{mixed}");
    assert!(tools.call("scatter", json!({ "ids": [post] })).unwrap_err().contains("along"));
}

#[test]
fn trees_are_scattered_over_a_field() {
    let (mut tools, session) = toolbox();
    let field = json!({ "objects": [{ "name": "field", "shape": { "type": "box", "size": [10, 1, 10] } }] });
    let field = call(&mut tools, "add_objects", field)["objects"][0]["id"].clone();
    let tree = call(&mut tools, "add_part", json!({ "part": "nature/tree", "position": [20, 0, 0] }));
    let tree = tree["objects"][0]["id"].clone();
    call(&mut tools, "scatter", json!({ "ids": [tree], "on": field, "count": 7 }));
    let id = |v: &Value| ObjectId(v.as_u64().unwrap() as u32);
    assert_eq!(session.lock().doc().linked_with(id(&tree)).len(), 8);
    assert!(tools.call("scatter", json!({ "ids": [field], "on": field, "count": 7 })).is_err());
}

#[test]
fn texts_are_written_and_changed() {
    let (mut tools, session) = toolbox();
    let shape = json!({ "type": "text", "text": "Merhaba", "height": 1 });
    let added = call(&mut tools, "add_objects", json!({ "objects": [{ "name": "sign", "shape": shape }] }));
    let id = added["objects"][0]["id"].clone();
    let wide = |v: &Value| v["world_bounds"]["max"][0].as_f64().unwrap();
    assert!(wide(&added["objects"][0]) > 1.0);
    let shown = call(&mut tools, "get_object", json!({ "id": id }));
    assert_eq!(shown["shape"]["text"], "Merhaba");
    assert!(shown["shape"].get("letters").is_none(), "outlines would fill the conversation");
    let update = json!({ "updates": [{ "id": id, "shape": { "type": "text", "text": "Hi", "height": 1 } }] });
    assert!(wide(&call(&mut tools, "update_objects", update)["objects"][0]) < 1.0);
    let wrong = json!({ "updates": [{ "id": id, "shape": { "type": "text", "font": "nothing" } }] });
    assert!(tools.call("update_objects", wrong).unwrap_err().contains("Arial"));
    assert_eq!(session.lock().doc().objects().len(), 1);
}
