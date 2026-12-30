//! Numbers that cannot be used are reported, and nothing changes.

use polyonga_ai::tools::definitions;
use polyonga_ai::{SharedSession, Toolbox};
use serde_json::{Value, json};

fn toolbox() -> (Toolbox, SharedSession) {
    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("no pictures here".into()));
    tools.call("add_objects", json!({ "objects": [{ "name": "a", "shape": { "type": "box" } }] })).unwrap();
    (tools, session)
}

#[test]
fn numbers_out_of_range_are_reported() {
    let (mut tools, session) = toolbox();
    let revision = session.lock().revision();
    let shape = |shape: Value| json!({ "objects": [{ "name": "legs", "shape": shape }] });
    let update = |fields: Value| {
        let mut fields = fields;
        fields["id"] = json!(1);
        json!({ "updates": [fields] })
    };
    let op = |op: Value| json!({ "id": 1, "ops": [op] });
    let deep = json!({ "objects": [{ "children": [{ "name": "in", "cut": [{ "smooth": 200 }] }] }] });
    let stroke = json!({ "tool": "fill", "color": "red", "everything": true, "strength": 2 });
    for (tool, args, expected) in [
        (
            "add_objects",
            shape(json!({ "type": "cylinder", "sides": 500 })),
            "'legs': sides of the cylinder has to be between 3 and 128, not 500",
        ),
        (
            "add_objects",
            shape(json!({ "type": "box", "size": [1, 0, 1] })),
            "'legs': size of the box has to be at least 0.001, not 0",
        ),
        (
            "add_objects",
            shape(json!({ "type": "tube", "radius": 0.2, "thickness": 0.3 })),
            "'legs': thickness of the tube has to be between 0.004 and 0.196, not 0.3",
        ),
        ("add_objects", deep, "'in': smooth has to be between 0 and 180, not 200"),
        ("add_objects", json!({ "objects": [] }), "objects must not be empty"),
        ("update_objects", update(json!({ "smooth": -5 })), "updates[0].smooth has to be between 0 and 180, not -5"),
        (
            "update_objects",
            update(json!({ "shape": { "type": "stairs", "steps": 100 } })),
            "steps of the stairs has to be between 1 and 64, not 100",
        ),
        (
            "update_objects",
            update(json!({ "modifiers": [{ "type": "array", "count": 1000, "offset": [1, 0, 0] }] })),
            "count of the array modifier has to be between 1 and 256, not 1000",
        ),
        (
            "edit_mesh",
            op(json!({ "op": "loop_cut", "edge": [0, 1], "position": 1.5 })),
            "operation 1: position of the operation has to be between 0.02 and 0.98, not 1.5",
        ),
        (
            "set_palette",
            json!({ "swatches": [{ "name": "red", "metallic": 0.2 }, { "name": "red", "opacity": 0 }] }),
            "swatches[1].opacity has to be between 0.05 and 1, not 0",
        ),
        ("unwrap", json!({ "ids": [1], "angle": 90 }), "angle has to be between 1 and 85, not 90"),
        ("paint", json!({ "id": 1, "strokes": [stroke] }), "strokes[0].strength has to be between 0 and 1, not 2"),
        ("bake", json!({ "ids": [1], "strength": 1.2 }), "strength has to be between 0 and 1, not 1.2"),
        ("rig", json!({ "ids": [1], "fit": "chain", "count": 40 }), "count has to be between 1 and 32, not 40"),
        ("render_preview", json!({ "pitch": 120 }), "pitch has to be between -90 and 90, not 120"),
        ("render_preview", json!({ "views": vec!["front"; 10] }), "views can have up to 9 entries, not 10"),
        ("export_model", json!({ "path": "C:/x.glb", "levels": 9 }), "levels has to be between 0 and 3, not 9"),
        ("measure", json!({ "points": vec![[0, 0, 0]; 4] }), "points can have up to 3 entries, not 4"),
    ] {
        assert_eq!(tools.call(tool, args).unwrap_err(), expected, "{tool}");
    }
    assert_eq!(session.lock().revision(), revision, "nothing changed");
    // A rounded limit is close enough.
    let args = shape(json!({ "type": "rounded_box", "size": [0.3333, 1, 1], "radius": 0.1667 }));
    tools.call("add_objects", args).unwrap();
}

#[test]
fn every_tool_explains_itself() {
    let (mut tools, _) = toolbox();
    for def in definitions() {
        let topic = tools.call("get_catalog", json!({ "topic": def.name })).unwrap().text;
        let (_, fields) = topic.split_once("All fields: ").unwrap();
        assert_eq!(serde_json::from_str::<Value>(fields).unwrap(), def.input, "{}", def.name);
        let (description, short) = def.announced();
        for name in def.input["properties"].as_object().unwrap().keys() {
            let is_named = short["properties"].get(name).is_some() || description.contains(name.as_str());
            assert!(is_named, "{} hides {name}", def.name);
        }
        assert!(def.more.iter().all(|name| def.input["properties"].get(name).is_some()), "{}", def.name);
    }
    assert!(tools.call("get_catalog", json!({ "topic": "fly" })).unwrap_err().contains("only get_catalog"));
    let error = tools.call("edit_mesh", json!({ "id": 1, "ops": [{ "op": "explode" }] })).unwrap_err();
    assert!(error.contains("extrude_faces") && error.contains("topic edit_mesh"), "{error}");
}

/// The steps in the schemas are the ones that the tools understand.
#[test]
fn announced_steps_exist() {
    let (mut tools, _) = toolbox();
    for (tool, list, key) in [("edit_mesh", "ops", "op"), ("rig", "changes", "type"), ("animate", "changes", "type")] {
        let topic = tools.call("get_catalog", json!({ "topic": tool })).unwrap().text;
        let definition = definitions().into_iter().find(|d| d.name == tool).unwrap();
        let mut known: Vec<_> = definition.input["properties"][list]["items"]["properties"][key]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|kind| kind.as_str().unwrap().to_owned())
            .collect();
        for kind in &known {
            assert!(topic.contains(&format!("{{\"{key}\":\"{kind}\"")), "the topic {tool} leaves out {kind}");
        }
        let args = json!({ "id": 1, "ids": [1], "clip": "a", list: [{ key: "explode" }] });
        let error = tools.call(tool, args_for(tool, args)).unwrap_err();
        let mut real: Vec<_> = error.split('`').skip(3).step_by(2).map(str::to_owned).collect();
        known.sort();
        real.sort();
        assert_eq!(known, real, "{tool}: {error}");
    }
}

/// Keeps only the fields that the tool has.
fn args_for(tool: &str, mut args: Value) -> Value {
    let definition = definitions().into_iter().find(|d| d.name == tool).unwrap();
    args.as_object_mut().unwrap().retain(|name, _| definition.input["properties"].get(name).is_some());
    args
}
