//! Clips through the tools.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_render::headless;
use serde_json::{Value, json};

fn person() -> (Toolbox, SharedSession, u64) {
    let session = SharedSession::default();
    let renderer = || {
        let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
        runtime.block_on(headless::renderer())
    };
    let mut tools = Toolbox::new(session.clone(), renderer);
    tools.call("add_part", json!({ "part": "characters/person" })).unwrap();
    let id = json!(session.lock().doc().children(None).next().unwrap().id).as_u64().unwrap();
    tools.call("rig", json!({ "ids": [id], "fit": "person" })).unwrap();
    (tools, session, id)
}

fn call(tools: &mut Toolbox, args: Value) -> Value {
    let out = tools.call("animate", args).unwrap_or_else(|e| panic!("{e}"));
    serde_json::from_str(&out.text).unwrap()
}

fn frames(out: &Value, bone: &str) -> Vec<u64> {
    let keys = out["clip"]["keys"][bone].as_array().unwrap_or_else(|| panic!("no keys for {bone}: {out}"));
    keys.iter().map(|k| k["frame"].as_u64().unwrap()).collect()
}

#[test]
fn a_clip_is_made_shown_and_undone_in_one_step() {
    let (mut tools, session, id) = person();
    let before = session.lock().doc().clone();
    let out = tools
        .call(
            "animate",
            json!({ "id": id, "clip": "wave", "create": true, "length": 40, "rate": 24, "show": 10, "yaw": 0, "pitch": 5,
                "changes": [
                    { "type": "key", "frame": 0, "turns": { "left_upper_arm": [0, 0, 0], "head": [0, 0, 0] } },
                    { "type": "key", "frame": 10, "turns": { "left_upper_arm": [0, 0, 120] }, "easing": "slow_down" },
                    { "type": "key", "frame": 20, "reach": { "right_lower_arm": [-0.45, 1.2, 0.2] } },
                    { "type": "key", "frame": 30, "shift": [0, 0.1, 0] },
                ] }),
        )
        .unwrap();
    if let Ok(folder) = std::env::var("POLYONGA_SHEET") {
        std::fs::write(std::path::Path::new(&folder).join("ai_clip.png"), out.png.as_ref().unwrap()).unwrap();
    }
    assert!(out.png.is_some());
    let out: Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(
        (&out["clip"]["length"], &out["clip"]["rate"], &out["clip"]["loops"]),
        (&json!(40), &json!(24), &json!(true))
    );
    assert_eq!((frames(&out, "left_upper_arm"), frames(&out, "head")), (vec![0, 10], vec![0]));
    // Reaching takes the upper arm along.
    assert_eq!((frames(&out, "right_upper_arm"), frames(&out, "hips")), (vec![20], vec![30]));
    let key = &out["clip"]["keys"]["left_upper_arm"][1];
    assert!(key["easing"] == "slow_down" && (key["angles"][2].as_f64().unwrap() - 120.0).abs() < 0.1, "{key}");
    assert!((out["clip"]["keys"]["hips"][0]["shift"][1].as_f64().unwrap() - 0.1).abs() < 1e-3);
    // The pose of the project stays, and one call is one step.
    assert!(!session.lock().doc().objects().iter().any(|o| o.rig.as_ref().is_some_and(|r| r.is_posed())));
    let object = tools.call("get_object", json!({ "id": id })).unwrap();
    assert!(object.text.contains("\"clips\":[{") && object.text.contains("wave"));
    tools.call("undo", Value::Null).unwrap();
    assert_eq!(session.lock().doc(), &before);
}

#[test]
fn keys_are_moved_copied_eased_and_deleted() {
    let (mut tools, _, id) = person();
    let turn = |frame: u32, angle: f32| json!({ "type": "key", "frame": frame, "turns": { "chest": [angle, 0, 0], "head": [0, angle, 0] } });
    let out = call(
        &mut tools,
        json!({ "id": id, "clip": "nod", "create": true, "loops": false,
            "changes": [turn(0, 0.0), turn(5, 20.0), turn(10, 0.0),
                { "type": "copy", "bones": ["head"], "from": 0, "until": 10, "to": 20 },
                { "type": "move", "from": 5, "by": 2 },
                { "type": "ease", "bones": ["chest"], "easing": "linear" },
                { "type": "delete", "bones": ["head"], "from": 10 },
            ] }),
    );
    assert_eq!((frames(&out, "chest"), frames(&out, "head")), (vec![0, 7, 10], vec![0, 7, 20, 25, 30]));
    assert!(out["clip"]["keys"]["chest"].as_array().unwrap().iter().all(|k| k["easing"] == "linear"));
    assert_eq!(out["clip"]["keys"]["head"][0]["easing"], "smooth");

    let out =
        call(&mut tools, json!({ "id": id, "clip": "nod again", "copy_of": "nod", "rename": "yes", "length": 60 }));
    assert_eq!((&out["clip"]["name"], out["clips"].as_array().unwrap().len()), (&json!("yes"), 2));
    // Only looking changes nothing.
    assert_eq!(call(&mut tools, json!({ "id": id, "clip": "yes" }))["clip"], out["clip"]);
    let out = call(&mut tools, json!({ "id": id, "clip": "nod", "delete": true }));
    assert_eq!(out["clips"][0]["name"], "yes");
}

#[test]
fn saved_poses_and_both_sides_become_keys() {
    let (mut tools, _, id) = person();
    let changes = json!([
        { "type": "turn", "bone": "left_upper_arm", "angles": [0, 0, 100] },
        { "type": "save_pose", "name": "up" },
        { "type": "reset" },
    ]);
    tools.call("rig", json!({ "ids": [id], "changes": changes })).unwrap();
    let out = call(
        &mut tools,
        json!({ "id": id, "clip": "arms", "create": true, "changes": [
            { "type": "key", "frame": 0, "pose": "up" },
            { "type": "key", "frame": 15, "pose": "up", "mirrored": true },
            { "type": "key", "frame": 15, "turns": { "left_upper_leg": [20, 0, 0] }, "both_sides": true },
            // The end of a loop is its start.
            { "type": "key", "frame": 30, "turns": { "head": [10, 0, 0] } },
        ] }),
    );
    assert_eq!((frames(&out, "left_upper_arm"), frames(&out, "right_upper_arm")), (vec![0, 15], vec![15]));
    assert_eq!((frames(&out, "right_upper_leg"), frames(&out, "head")), (vec![15], vec![0]));
}

/// Also writes pictures of the movements when `POLYONGA_SHEET` names a folder.
#[test]
fn ready_movements_can_be_changed() {
    let (mut tools, session, id) = person();
    for (kind, length, loops) in [("idle", 60, true), ("walk", 32, true), ("run", 20, true), ("jump", 36, false)] {
        let out = call(&mut tools, json!({ "id": id, "clip": kind, "ready": kind }));
        assert_eq!((&out["clip"]["length"], &out["clip"]["loops"]), (&json!(length), &json!(loops)));
        assert_eq!(out["clip"].get("seam"), loops.then_some(&json!("smooth")));
        let Ok(folder) = std::env::var("POLYONGA_SHEET") else { continue };
        for i in 0..8 {
            let frame = length as f32 * i as f32 / if loops { 8.0 } else { 7.0 };
            let show = json!({ "id": id, "clip": kind, "show": frame, "yaw": 65, "pitch": 8 });
            let png = tools.call("animate", show).unwrap().png.unwrap();
            std::fs::write(std::path::Path::new(&folder).join(format!("move_{kind}_{i}.png")), png).unwrap();
        }
    }
    let steps = session.lock().revision();
    let walk = call(&mut tools, json!({ "id": id, "clip": "walk" }));
    let limp = call(&mut tools, json!({ "id": id, "clip": "limp", "copy_of": "walk", "mirror": true, "length": 40 }));
    let (left, right) = (&walk["clip"]["keys"]["left_foot"], &limp["clip"]["keys"]["right_foot"]);
    assert_eq!(left[2]["angles"][0], right[2]["angles"][0]);
    assert!(session.lock().revision() > steps);

    // A jump at the end is told with its bone, and can be taken away.
    let turn = |frame: u32, angle: f32| json!({ "type": "key", "frame": frame, "turns": { "head": [angle, 0, 0] } });
    let changes = json!([turn(0, 0.0), turn(30, 0.0), turn(15, 20.0)]);
    call(&mut tools, json!({ "id": id, "clip": "nod", "create": true, "loops": false, "changes": changes }));
    let end = json!([{ "type": "key", "frame": 30, "turns": { "head": [15, 0, 0] } }]);
    let out = call(&mut tools, json!({ "id": id, "clip": "nod", "loops": false, "changes": end }));
    assert!(out["clip"].get("seam").is_none());
    let seam = call(&mut tools, json!({ "id": id, "clip": "nod", "loops": true }))["clip"]["seam"].clone();
    assert_eq!(seam["degrees"]["bone"], "head");
    assert!((seam["degrees"]["value"].as_f64().unwrap() - 15.0).abs() < 0.1, "{seam}");
    let out = call(&mut tools, json!({ "id": id, "clip": "nod", "join": true }));
    assert_eq!((&out["clip"]["seam"], frames(&out, "head")), (&json!("smooth"), vec![0, 15]));
}

#[test]
fn mistakes_change_nothing_and_are_explained() {
    let (mut tools, session, id) = person();
    call(&mut tools, json!({ "id": id, "clip": "a", "create": true }));
    let revision = session.lock().revision();
    for (args, expected) in [
        (json!({ "id": id, "clip": "b", "show": 1 }), "there is no clip 'b', only a"),
        (json!({ "id": id, "clip": "a", "create": true }), "already has this name"),
        (
            json!({ "id": id, "clip": "a", "changes": [{ "type": "key", "frame": 31, "turns": { "head": [0, 0, 0] } }] }),
            "after the end",
        ),
        (json!({ "id": id, "clip": "a", "changes": [{ "type": "key", "frame": 3 }] }), "a key needs"),
        (
            json!({ "id": id, "clip": "a", "changes": [{ "type": "key", "frame": 3, "turns": { "wing": [0, 0, 0] } }] }),
            "no bone 'wing'",
        ),
        (json!({ "id": id, "clip": "a", "changes": [{ "type": "move", "by": 3 }] }), "no such keys"),
        (json!({ "id": id, "clip": "a", "changes": [{ "type": "ease", "easing": "bounce" }] }), "bounce"),
        // A wrong word must not make a change work on all keys.
        (json!({ "id": id, "clip": "a", "changes": [{ "type": "delete", "bone": ["head"] }] }), "bone"),
        (json!({ "id": id, "clip": "a", "length": 0 }), "between 1 and 10000"),
        (json!({ "id": id, "clip": "a", "show": 31 }), "between 0 and 30"),
        (json!({ "id": id, "clip": "c", "ready": "fly" }), "fly"),
        (json!({ "id": id, "clip": "c", "ready": "run", "copy_of": "a" }), "either"),
        (json!({ "id": 999, "clip": "a" }), "no skeleton"),
    ] {
        let error = tools.call("animate", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    assert_eq!(session.lock().revision(), revision);
}

#[test]
fn exported_models_have_their_clips() {
    let (mut tools, _, id) = person();
    call(&mut tools, json!({ "id": id, "clip": "walk", "ready": "walk" }));
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("animating");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("person.glb");
    let mut write = |skeleton: Option<bool>| {
        let args = json!({ "path": path, "skeleton": skeleton, "overwrite": true });
        tools.call("export_model", args).unwrap().text
    };
    let with = write(None);
    assert!(with.contains(" bones and 1 clips to "), "{with}");
    let without = write(Some(false));
    assert!(!without.contains("bones"), "{without}");
}
