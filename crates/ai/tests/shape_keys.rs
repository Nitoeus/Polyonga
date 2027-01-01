//! Shape keys through the tools.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::{Document, ObjectId};
use polyonga_render::headless;
use serde_json::{Value, json};

fn call(tools: &mut Toolbox, name: &str, args: Value) -> Value {
    let out = tools.call(name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
}

/// A box of two meters that stands on the ground.
fn head(more: Value) -> (Toolbox, SharedSession) {
    let session = SharedSession::default();
    let renderer = || {
        let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
        runtime.block_on(headless::renderer())
    };
    let mut tools = Toolbox::new(session.clone(), renderer);
    let mut object = json!({ "name": "head", "shape": { "type": "box", "size": [2, 2, 2] } });
    object.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    call(&mut tools, "add_objects", json!({ "objects": [object] }));
    (tools, session)
}

/// Points of the mesh whose place fits.
fn points(tools: &mut Toolbox, is_wanted: impl Fn([f64; 3]) -> bool) -> Vec<usize> {
    let mesh = call(tools, "get_object", json!({ "id": 1, "include_mesh": true }));
    let places = mesh["vertices"].as_array().unwrap().iter();
    let places = places.map(|v| [0, 1, 2].map(|i| v[i].as_f64().unwrap()));
    places.enumerate().filter(|(_, p)| is_wanted(*p)).map(|(i, _)| i).collect()
}

fn lift(verts: &[usize], by: f64) -> Value {
    json!([{ "op": "move_verts", "verts": verts, "offset": [0, by, 0] }])
}

/// Adds a key that lifts the upper points by a meter.
fn tall(tools: &mut Toolbox) {
    let top = points(tools, |p| p[1] > 1.0);
    call(tools, "edit_mesh", json!({ "id": 1, "shape_key": "tall", "ops": lift(&top, 1.0) }));
}

fn keys(tools: &mut Toolbox) -> Value {
    call(tools, "get_object", json!({ "id": 1 }))["shape_keys"].clone()
}

fn height(tools: &mut Toolbox) -> f64 {
    call(tools, "get_object", json!({ "id": 1 }))["world_bounds"]["max"][1].as_f64().unwrap()
}

fn set(tools: &mut Toolbox, values: Value) {
    call(tools, "update_objects", json!({ "updates": [{ "id": 1, "shape_values": values }] }));
}

fn doc(session: &SharedSession) -> Document {
    session.lock().doc().clone()
}

/// Runs a call and checks that a single undo takes it back.
fn one_step(tools: &mut Toolbox, session: &SharedSession, name: &str, args: Value) -> Value {
    let before = doc(session);
    let out = call(tools, name, args);
    let after = doc(session);
    assert_ne!(after, before);
    call(tools, "undo", json!({}));
    assert_eq!(doc(session), before, "{name} is one step");
    call(tools, "undo", json!({ "redo": true }));
    assert_eq!(doc(session), after);
    out
}

#[test]
fn keys_are_made_moved_and_mixed() {
    let (mut tools, session) = head(json!({}));
    let top = points(&mut tools, |p| p[1] > 1.0);
    assert_eq!(top.len(), 4);
    let ops = lift(&top[..1], 0.5);
    let out = one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "shape_key": " tall ", "ops": ops }));
    assert_eq!(out["objects"][0]["shape_keys"], 1);
    assert_eq!(keys(&mut tools), json!([{ "name": "tall", "value": 0, "moved_points": 1 }]));
    assert_eq!(height(&mut tools), 2.0, "the rest stays");

    // Moves add up, and others are left alone.
    let ops = json!([lift(&top[..1], 0.5)[0], lift(&top[1..], 1.0)[0]]);
    one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "shape_key": "tall", "ops": ops }));
    one_step(
        &mut tools,
        &session,
        "update_objects",
        json!({ "updates": [{ "id": 1, "shape_values": { "tall": 0.5 } }] }),
    );
    assert_eq!(keys(&mut tools), json!([{ "name": "tall", "value": 0.5, "moved_points": 4 }]));
    assert_eq!(height(&mut tools), 2.5);

    // The rest changes below the key.
    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": lift(&top, 1.0) }));
    assert_eq!(height(&mut tools), 3.5);
}

#[test]
fn new_faces_go_through_all_keys() {
    let (mut tools, session) = head(json!({}));
    tall(&mut tools);
    let mesh = call(&mut tools, "get_object", json!({ "id": 1, "include_mesh": true }));
    let top = mesh["faces"].as_array().unwrap().iter().position(|f| f["normal"][1] == 1).unwrap();
    let inset = json!({ "op": "inset_faces", "faces": [top], "amount": 0.5 });
    // Moved in the same call, which must not get lost in the new points.
    let corners = points(&mut tools, |p| p[1] > 1.0);
    let ops = json!([inset, lift(&corners, 1.0)[0]]);
    one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "shape_key": "tall", "ops": ops }));
    assert_eq!(keys(&mut tools)[0]["moved_points"], 8);
    assert_eq!(height(&mut tools), 2.0);
    set(&mut tools, json!({ "tall": 1 }));
    assert_eq!(height(&mut tools), 4.0);
}

#[test]
fn keys_are_renamed_mirrored_and_deleted() {
    let (mut tools, session) = head(json!({}));
    let corner = points(&mut tools, |p| p[1] > 1.0 && p[0] > 0.0);
    let ops = json!([{ "op": "move_verts", "verts": corner, "offset": [0.5, 1, 0] }]);
    let args =
        json!({ "id": 1, "shape_key": "wink", "ops": ops, "mirror_key": "wink_right", "rename_key": "wink_left" });
    one_step(&mut tools, &session, "edit_mesh", args);
    let names: Vec<_> = keys(&mut tools).as_array().unwrap().iter().map(|k| k["name"].clone()).collect();
    assert_eq!(names, ["wink_left", "wink_right"]);
    set(&mut tools, json!({ "wink_right": 1 }));
    let bounds = call(&mut tools, "get_object", json!({ "id": 1 }))["world_bounds"].clone();
    assert_eq!(bounds, json!({ "min": [-1.5, 0, -1], "max": [1, 3, 1] }));
    one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "shape_key": "wink_right", "delete_key": true }));
    assert_eq!(keys(&mut tools).as_array().unwrap().len(), 1);
    assert_eq!(height(&mut tools), 2.0);
    call(&mut tools, "edit_mesh", json!({ "id": 1, "shape_key": "wink_left", "delete_key": true }));
    assert_eq!(keys(&mut tools), Value::Null);
}

#[test]
fn strokes_change_only_the_key() {
    let (mut tools, session) = head(json!({ "modifiers": [{ "type": "mirror", "axis": "x", "offset": 3 }] }));
    let strokes =
        json!([{ "brush": "grab", "points": [[3, 2, 0]], "radius": 0.8, "strength": 1, "offset": [0, 1, 0] }]);
    let args = json!({ "id": 1, "detail": 0.25, "strokes": strokes, "shape_key": "horn" });
    one_step(&mut tools, &session, "sculpt", args);
    assert!((height(&mut tools) - 2.0).abs() < 0.05);
    assert!(keys(&mut tools)[0]["moved_points"].as_u64().unwrap() > 5);
    set(&mut tools, json!({ "horn": 1 }));
    assert!(height(&mut tools) > 2.7, "{}", height(&mut tools));

    // The same surface again without a key moves the rest together with the key.
    call(&mut tools, "sculpt", json!({ "id": 1, "strokes": strokes }));
    assert!(height(&mut tools) > 3.4, "{}", height(&mut tools));
}

#[test]
fn modifiers_and_repairs_keep_the_keys() {
    let mirror = json!({ "modifiers": [{ "type": "mirror", "axis": "x", "offset": 3 }] });
    let (mut tools, session) = head(mirror);
    tall(&mut tools);
    set(&mut tools, json!({ "tall": 1 }));
    assert_eq!(height(&mut tools), 3.0);
    one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "apply_modifiers": true }));
    assert_eq!((height(&mut tools), &keys(&mut tools)[0]["moved_points"]), (3.0, &json!(8)));

    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": [{ "op": "delete_faces", "faces": [0] }] }));
    one_step(&mut tools, &session, "check_mesh", json!({ "repair": true }));
    assert_eq!(call(&mut tools, "check_mesh", json!({}))["problems"], json!([]));
    assert_eq!((height(&mut tools), &keys(&mut tools)[0]["moved_points"]), (3.0, &json!(8)));
}

#[test]
fn linked_copies_get_the_same_key() {
    let (mut tools, session) = head(json!({}));
    let copy = call(&mut tools, "duplicate_objects", json!({ "ids": [1], "offset": [5, 0, 0], "linked": true }));
    let top = points(&mut tools, |p| p[1] > 1.0);
    one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "shape_key": "tall", "ops": lift(&top, 1.0) }));
    set(&mut tools, json!({ "tall": 1 }));
    let copy = call(&mut tools, "get_object", json!({ "id": copy["objects"][0]["id"] }));
    assert_eq!((&copy["world_bounds"]["max"][1], &copy["shape_keys"][0]["moved_points"]), (&json!(3), &json!(4)));
    assert_eq!(doc(&session).objects().len(), 2);
}

#[test]
fn what_the_user_edits_goes_on() {
    let (mut tools, session) = head(json!({}));
    tall(&mut tools);
    let top = points(&mut tools, |p| p[1] > 1.0);
    session.lock().edit(|doc| doc.edit_morph(ObjectId(1), Some("tall"))).unwrap();
    assert_eq!(keys(&mut tools)[0]["edited_by_user"], true);
    one_step(&mut tools, &session, "edit_mesh", json!({ "id": 1, "shape_key": "taller", "ops": lift(&top, 3.0) }));
    let active =
        |session: &SharedSession| session.lock().doc().get(ObjectId(1)).unwrap().active_morph().map(str::to_owned);
    assert_eq!((active(&session).as_deref(), height(&mut tools)), (Some("tall"), 3.0));
    call(&mut tools, "edit_mesh", json!({ "id": 1, "shape_key": "tall", "rename_key": "high" }));
    assert_eq!(active(&session).as_deref(), Some("high"));
    // Without a key, the change goes where the user works.
    let mesh = call(&mut tools, "get_object", json!({ "id": 1, "include_mesh": true }));
    let edge = json!([mesh["faces"][0]["verts"][0], mesh["faces"][0]["verts"][1]]);
    let ops = json!([lift(&top, 0.5)[0], { "op": "mark_edges", "edges": [edge] }]);
    call(&mut tools, "edit_mesh", json!({ "id": 1, "ops": ops }));
    session.lock().edit(|doc| doc.edit_morph(ObjectId(1), None)).unwrap();
    assert_eq!(height(&mut tools), 2.0);
    let marked = call(&mut tools, "get_object", json!({ "id": 1, "include_mesh": true }))["sharp_edges"].clone();
    assert_eq!(marked.as_array().unwrap().len(), 1, "marks belong to the rest as well");
    set(&mut tools, json!({ "high": 1 }));
    assert_eq!(height(&mut tools), 3.5);
    session.lock().edit(|doc| doc.edit_morph(ObjectId(1), Some("high"))).unwrap();
    call(&mut tools, "edit_mesh", json!({ "id": 1, "shape_key": "high", "delete_key": true }));
    assert_eq!((active(&session), height(&mut tools)), (None, 2.0));
}

fn clip(tools: &mut Toolbox, changes: Value) -> Value {
    call(tools, "animate", json!({ "id": 1, "clip": "blink", "changes": changes }))["clip"].clone()
}

fn frames(clip: &Value, key: &str) -> Vec<(u64, f64)> {
    let keys = clip["shapes"][key].as_array().unwrap_or_else(|| panic!("no keys for {key}: {clip}"));
    keys.iter().map(|k| (k["frame"].as_u64().unwrap(), k["value"].as_f64().unwrap())).collect()
}

#[test]
fn clips_move_shape_keys() {
    let (mut tools, session) = head(json!({}));
    let top = points(&mut tools, |p| p[1] > 1.0);
    for key in ["eye_left", "eye_right", "jaw"] {
        call(&mut tools, "edit_mesh", json!({ "id": 1, "shape_key": key, "ops": lift(&top, 1.0) }));
    }
    let create = json!({ "id": 1, "clip": "blink", "create": true });
    let error = tools.call("animate", create.clone()).unwrap_err();
    assert!(error.contains("rig tool") && error.contains("count 1"), "{error}");
    call(&mut tools, "rig", json!({ "ids": [1], "fit": "chain", "count": 1 }));

    let mut create = create;
    create["changes"] = json!([
        { "type": "key", "frame": 0, "shapes": { "eye_left": 0, "jaw": 0.25 }, "both_sides": true },
        { "type": "key", "frame": 5, "shapes": { "eye_left": 1, "eye_right": 0.5 }, "both_sides": true, "easing": "linear" },
    ]);
    let out = one_step(&mut tools, &session, "animate", create)["clip"].clone();
    assert_eq!(frames(&out, "eye_left"), [(0, 0.0), (5, 1.0)]);
    assert_eq!(frames(&out, "eye_right"), [(0, 0.0), (5, 0.5)]);
    assert_eq!((&out["shapes"]["eye_left"][1]["easing"], &out["keys"]), (&json!("linear"), &json!({})));
    assert_eq!(out["seam"], "smooth");
    let mut show = |frame| tools.call("animate", json!({ "id": 1, "clip": "blink", "show": frame })).unwrap().png;
    assert!(show(0).is_some() && show(0) != show(5), "pictures show the values");

    let out = clip(
        &mut tools,
        json!([
            { "type": "move", "shapes": ["eye_left"], "from": 5, "by": 3 },
            { "type": "copy", "shapes": ["eye_left"], "from": 8, "to": 20 },
            { "type": "delete", "shapes": ["eye_right"], "from": 5 },
            { "type": "delete", "shapes": ["jaw"] },
        ]),
    );
    assert_eq!(frames(&out, "eye_left"), [(0, 0.0), (8, 1.0), (20, 1.0)]);
    assert_eq!((frames(&out, "eye_right"), out["shapes"].get("jaw")), (vec![(0, 0.0)], None));

    // A jump at the end is told with the name of the key.
    clip(&mut tools, json!([{ "type": "copy", "shapes": ["eye_left"], "from": 8, "to": 30 }]));
    let seam = clip(&mut tools, json!([]))["seam"].clone();
    assert_eq!(seam["shape"], json!({ "shape_key": "eye_left", "value": 1 }));

    // Tracks go by the name of the key.
    call(&mut tools, "edit_mesh", json!({ "id": 1, "shape_key": "eye_left", "rename_key": "left" }));
    assert_eq!(frames(&clip(&mut tools, json!([])), "left").len(), 4);
}

#[test]
fn mistakes_change_nothing_and_are_explained() {
    let (mut tools, session) = head(json!({}));
    tall(&mut tools);
    call(&mut tools, "rig", json!({ "ids": [1], "fit": "chain", "count": 1 }));
    call(&mut tools, "animate", json!({ "id": 1, "clip": "blink", "create": true }));
    let (before, revision) = (doc(&session), session.lock().revision());
    let values = |values: Value| json!({ "updates": [{ "id": 1, "name": "new", "shape_values": values }] });
    let key = |shapes: Value| json!({ "id": 1, "clip": "blink", "changes": [{ "type": "key", "frame": 3, "shapes": shapes }] });
    let mesh = |ops: Value| json!({ "id": 1, "shape_key": "smile", "ops": ops });
    let good = lift(&[0], 1.0)[0].clone();
    let stroke = json!({ "brush": "inflate", "points": [], "radius": 0.2 });
    for (tool, args, expected) in [
        ("update_objects", values(json!({ "smile": 1 })), "no shape key 'smile', only tall"),
        ("update_objects", values(json!({ "tall": 20 })), "the value of 'tall' has to be between -10 and 10, not 20"),
        (
            "update_objects",
            json!({ "updates": [{ "id": 1, "shape": { "type": "box" }, "shape_values": { "tall": 1 } }] }),
            "a new shape has no shape keys",
        ),
        ("edit_mesh", mesh(json!([good, { "op": "merge_verts", "verts": [0, 99] }])), "operation 2: vertex index"),
        ("edit_mesh", mesh(json!([good, { "op": "mirror_half", "axis": "x" }])), "operation 2: mirror_half"),
        ("edit_mesh", mesh(json!([{ "op": "paint_faces", "faces": [0], "swatch": 1 }])), "without shape_key"),
        ("edit_mesh", json!({ "id": 1, "shape_key": " " }), "needs a name"),
        ("edit_mesh", json!({ "id": 1, "delete_key": true }), "name the key in shape_key"),
        ("edit_mesh", json!({ "id": 1, "shape_key": "smile", "delete_key": true }), "only tall"),
        ("edit_mesh", json!({ "id": 1, "shape_key": "smile", "rename_key": "grin" }), "only tall"),
        ("edit_mesh", json!({ "id": 1, "shape_key": "tall", "mirror_key": "tall" }), "already has this name"),
        ("edit_mesh", json!({ "id": 1, "shape_key": "tall", "ops": [good], "delete_key": true }), "together with"),
        ("edit_mesh", json!({ "id": 9, "shape_key": "tall" }), "object 9 does not exist"),
        ("sculpt", json!({ "id": 1, "shape_key": "smile", "strokes": [stroke] }), "at least one point"),
        ("animate", key(json!({ "smile": 1 })), "no shape key 'smile', only tall"),
        ("animate", key(json!({ "tall": -11 })), "between -10 and 10"),
        ("animate", key(json!({})), "or shapes"),
        (
            "animate",
            json!({ "id": 1, "clip": "blink", "changes": [{ "type": "delete", "shapes": ["tall"] }] }),
            "no clip has keys for the shape key 'tall'",
        ),
    ] {
        let error = tools.call(tool, args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    assert_eq!((doc(&session), session.lock().revision()), (before, revision));
}
