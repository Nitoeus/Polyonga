//! Skeletons and poses through the tools.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_render::headless;
use serde_json::{Value, json};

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
    serde_json::from_str(&out.text).unwrap()
}

fn person() -> (Toolbox, SharedSession, u64) {
    let (mut tools, session) = toolbox();
    tools.call("add_part", json!({ "part": "characters/person" })).unwrap();
    let id = json!(session.lock().doc().children(None).next().unwrap().id).as_u64().unwrap();
    (tools, session, id)
}

fn bone<'a>(out: &'a Value, name: &str) -> &'a Value {
    out["bones"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap_or_else(|| panic!("no {name}"))
}

fn place(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
}

#[test]
fn a_person_gets_a_skeleton_and_a_pose() {
    let (mut tools, session, id) = person();
    let out = call(&mut tools, "rig", json!({ "ids": [id], "fit": "person" }));
    assert_eq!(out["bones"].as_array().unwrap().len(), 19);
    let out = call(
        &mut tools,
        "rig",
        json!({ "ids": [id], "changes": [
            { "type": "joint", "bone": "left_upper_arm", "to": [0.5, 0.85, 0.0] },
            { "type": "add", "parent": "left_hand", "name": "left_thumb", "to": [0.5, 0.5, 0.1] },
            { "type": "reach", "bone": "left_lower_arm", "to": [0.45, 1.2, 0.2] },
            { "type": "turn", "bone": "head", "angles": [0, 30, 0] },
        ]}),
    );
    assert_eq!(out["bones"].as_array().unwrap().len(), 21);
    assert_eq!(place(&bone(&out, "right_upper_arm")["tail"])[0], -0.5);
    assert!(bone(&out, "right_thumb")["parent"] == "right_hand");
    let wrist = place(&bone(&out, "left_lower_arm")["posed_tail"]);
    assert!((wrist[0] - 0.45).abs() < 0.01 && (wrist[1] - 1.2).abs() < 0.01, "{wrist:?}");
    assert!(bone(&out, "right_lower_arm").get("posed_tail").is_none(), "only one side is posed");

    // One call is one step.
    call(&mut tools, "get_object", json!({ "id": id }));
    tools.call("undo", Value::Null).unwrap();
    let object = call(&mut tools, "get_object", json!({ "id": id }));
    assert_eq!(object["bones"].as_array().unwrap().len(), 19);
    assert!(!session.lock().doc().objects().iter().any(|o| o.rig.as_ref().is_some_and(|r| r.is_posed())));
}

#[test]
fn parts_follow_a_bone_by_name() {
    let (mut tools, session, id) = person();
    let part = session.lock().doc().objects().iter().find(|o| !o.is_group()).unwrap().id;
    call(
        &mut tools,
        "rig",
        json!({ "ids": [id], "fit": "person", "changes": [{ "type": "follow", "ids": [part], "bone": "chest" }] }),
    );
    assert_eq!(call(&mut tools, "get_object", json!({ "id": part }))["follows_bone"], "chest");
    call(&mut tools, "rig", json!({ "ids": [part], "changes": [{ "type": "follow", "ids": [part] }] }));
    assert!(call(&mut tools, "get_object", json!({ "id": part })).get("follows_bone").is_none());
    let out = call(&mut tools, "rig", json!({ "ids": [id], "changes": [{ "type": "remove" }] }));
    assert!(out["bones"].is_null());
}

#[test]
fn mistakes_change_nothing_and_are_explained() {
    let (mut tools, session, id) = person();
    let revision = session.lock().revision();
    let error = tools.call("rig", json!({ "ids": [id] })).unwrap_err();
    assert!(error.contains("fit a template first"), "{error}");
    let wrong =
        json!({ "ids": [id], "fit": "person", "changes": [{ "type": "turn", "bone": "wing", "angles": [0, 0, 0] }] });
    let error = tools.call("rig", wrong).unwrap_err();
    assert!(error.contains("no bone 'wing', only hips"), "{error}");
    assert!(session.lock().doc().objects().iter().all(|o| o.rig.is_none()));
    assert!(tools.call("rig", json!({ "ids": [999], "fit": "chain" })).is_err());
    assert!(tools.call("rig", json!({ "ids": [id], "fit": "chain", "changes": [{ "type": "fly" }] })).is_err());
    assert_eq!(session.lock().revision(), revision);
}

#[test]
fn weights_are_painted_and_shown() {
    let (mut tools, session, id) = person();
    call(&mut tools, "rig", json!({ "ids": [id], "fit": "person" }));
    let out = tools
        .call(
            "paint_weights",
            json!({ "id": id, "show": "left_hand", "yaw": 0, "pitch": 5, "strokes": [
                { "bone": "left_hand", "points": [[0.1, 1.0, 0.3], [0.2, 0.9, 0.3]], "radius": 0.2, "strength": 1 },
                { "bone": "left_hand", "tool": "smooth", "points": [[0.1, 1.0, 0.3]], "radius": 0.2 },
            ]}),
        )
        .unwrap();
    if let Ok(folder) = std::env::var("POLYONGA_SHEET") {
        std::fs::write(std::path::Path::new(&folder).join("ai_weights.png"), out.png.as_ref().unwrap()).unwrap();
    }
    assert!(out.png.is_some());
    let out: Value = serde_json::from_str(&out.text).unwrap();
    let painted = out["painted"].as_array().unwrap();
    assert!(!painted.is_empty());
    let part = painted[0]["id"].as_u64().unwrap();
    assert!(painted[0]["weights"]["left_hand"].as_f64().unwrap() > 0.0);
    assert!(painted[0]["weights"]["right_hand"].as_f64().unwrap() > 0.0, "{painted:?}");
    let object = call(&mut tools, "get_object", json!({ "id": part }));
    assert_eq!(object["weights"], painted[0]["weights"]);
    // One call is one step, and a reset leaves nothing.
    call(&mut tools, "paint_weights", json!({ "id": id, "reset": [id] }));
    let count = || session.lock().doc().objects().iter().filter(|o| o.weights.is_some()).count();
    assert_eq!(count(), 0);
    tools.call("undo", Value::Null).unwrap();
    assert_eq!(count(), painted.len());
    tools.call("undo", Value::Null).unwrap();
    assert_eq!(count(), 0);
    let mistakes = [
        (json!({ "id": id }), "give strokes"),
        (
            json!({ "id": id, "strokes": [{ "bone": "tail", "points": [[0, 0, 0]], "radius": 0.1 }] }),
            "there is no bone",
        ),
        (json!({ "id": id, "strokes": [{ "bone": "head", "points": [], "radius": 0.1 }] }), "needs points"),
        (json!({ "id": id, "strokes": [{ "bone": "head", "points": [[0, 0, 0]], "radius": 0 }] }), "needs points"),
    ];
    for (args, expected) in mistakes {
        let error = tools.call("paint_weights", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn poses_are_saved_and_taken_again() {
    let (mut tools, _, id) = person();
    let changes = json!([
        { "type": "turn", "bone": "left_upper_arm", "angles": [0, 0, 100] },
        { "type": "save_pose", "name": "wave" },
        { "type": "reset" },
        { "type": "save_pose", "name": "rest" },
        { "type": "apply_pose", "name": "wave", "mirrored": true },
    ]);
    let out = call(&mut tools, "rig", json!({ "ids": [id], "fit": "person", "changes": changes }));
    assert_eq!(out["poses"], json!(["wave", "rest"]));
    assert!(bone(&out, "left_lower_arm").get("posed_tail").is_none());
    assert!(bone(&out, "right_lower_arm").get("posed_tail").is_some());
    let changes = json!([
        { "type": "mirror_pose" },
        { "type": "rename_pose", "pose": "rest", "name": "idle" },
        { "type": "delete_pose", "name": "wave" },
    ]);
    let out = call(&mut tools, "rig", json!({ "ids": [id], "changes": changes }));
    assert_eq!(out["poses"], json!(["idle"]));
    assert!(bone(&out, "left_lower_arm").get("posed_tail").is_some());
    let error = tools.call("rig", json!({ "ids": [id], "changes": [{ "type": "apply_pose", "name": "wave" }] }));
    assert!(error.unwrap_err().contains("does not exist"));
}
