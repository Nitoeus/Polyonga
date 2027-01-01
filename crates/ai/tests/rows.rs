//! Rows of copies along a line, which the tools can change later.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::ObjectId;
use serde_json::{Value, json};

fn call(tools: &mut Toolbox, name: &str, args: Value) -> Value {
    let out = tools.call(name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
}

/// A row of four fence pieces of a meter along x. Returns its group.
fn fence() -> (Toolbox, SharedSession, Value) {
    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("not needed".into()));
    let piece = json!({ "name": "piece", "shape": { "type": "box", "size": [1, 1, 0.1] }, "position": [0, 0, 9] });
    call(&mut tools, "add_objects", json!({ "objects": [piece] }));
    let row = call(&mut tools, "scatter", json!({ "ids": [1], "along": [[0, 0, 0], [4, 0, 0]] }));
    (tools, session, row["objects"][0]["id"].clone())
}

fn get(tools: &mut Toolbox, id: &Value) -> Value {
    call(tools, "get_object", json!({ "id": id }))
}

#[test]
fn a_row_tells_its_line_and_gets_another_one() {
    let (mut tools, session, row) = fence();
    let before = get(&mut tools, &row);
    let line = json!({ "along": [[0, 0, 0], [4, 0, 0]], "spacing": 1, "turns": true, "round": false, "quarters": 0 });
    assert_eq!(before["row"], line);
    let copies = before["children"].as_array().unwrap().clone();
    assert_eq!((copies.len(), &get(&mut tools, &copies[2])["in_row"]), (4, &row));

    // Through one of the copies. What is left out stays.
    let doc = session.lock().doc().clone();
    let corner = json!([[0, 0, 0], [4, 0, 0], [4, 0, 3]]);
    let out = call(&mut tools, "scatter", json!({ "ids": [copies[1]], "along": corner }));
    assert_eq!(out["objects"][0]["id"], row);
    let after = get(&mut tools, &row);
    assert_eq!((&after["row"]["along"], &after["row"]["spacing"]), (&corner, &json!(1)));
    assert_eq!(after["world_bounds"]["max"], json!([4.05, 1, 3]));
    let now = after["children"].as_array().unwrap();
    assert_eq!((now.len(), &now[..4]), (7, &copies[..]), "the old copies stay");
    call(&mut tools, "undo", json!({}));
    assert_eq!(session.lock().doc(), &doc, "one call is one step");

    let args = json!({ "ids": [row], "along": corner, "spacing": 2, "turns": false, "round": true, "quarters": 1 });
    call(&mut tools, "scatter", args);
    let all = get(&mut tools, &row)["row"].clone();
    let wanted = json!({ "along": corner, "spacing": 2, "turns": false, "round": true, "quarters": 1 });
    assert_eq!(all, wanted);
    // The same words bring back the same row.
    let args = json!({ "ids": [row], "along": corner });
    call(&mut tools, "scatter", args);
    assert_eq!(get(&mut tools, &row)["row"], wanted);
}

#[test]
fn larger_rows_are_measured_in_the_world() {
    let (mut tools, session, row) = fence();
    let place = json!({ "id": row, "scale": [2, 2, 2], "position": [10, 0, 0], "rotation": [0, 90, 0] });
    call(&mut tools, "update_objects", json!({ "updates": [place] }));
    let shown = get(&mut tools, &row);
    assert_eq!(shown["row"]["spacing"], 2);
    let line = json!([[0, 0, 0], [0, 0, 12]]);
    call(&mut tools, "scatter", json!({ "ids": [row], "along": line, "spacing": 4 }));
    let after = get(&mut tools, &row);
    assert_eq!((&after["row"]["along"], &after["row"]["spacing"]), (&line, &json!(4)));
    // Every four meters from the start to the end.
    assert_eq!(after["children"].as_array().unwrap().len(), 4);
    let middle = |i: usize| {
        let id = ObjectId(after["children"][i].as_u64().unwrap() as u32);
        session.lock().doc().world_matrix(id).w_axis.z
    };
    assert!((middle(3) - middle(0) - 12.0).abs() < 1e-3);

    // Stretched in one direction only.
    let (mut tools, _, row) = fence();
    call(&mut tools, "update_objects", json!({ "updates": [{ "id": row, "scale": [2, 1, 1] }] }));
    let shown = get(&mut tools, &row);
    assert_eq!(shown["row"]["spacing"], 2);
    let args = json!({ "ids": [row], "along": [[0, 0, 0], [0, 0, 6]], "spacing": 2 });
    call(&mut tools, "scatter", args);
    let after = get(&mut tools, &row);
    assert_eq!((&after["row"]["spacing"], after["children"].as_array().unwrap().len()), (&json!(2), 4));
}

#[test]
fn impossible_lines_change_nothing() {
    let (mut tools, session, row) = fence();
    let revision = session.lock().revision();
    let line = json!([[0, 0, 0], [4, 0, 0]]);
    for (args, expected) in [
        (json!({ "ids": [row], "along": [[0, 0, 0]] }), "two places"),
        (json!({ "ids": [row], "along": [[0, 0, 0], [90000, 0, 0]], "spacing": 0.01 }), "larger distance"),
        (json!({ "ids": [row], "along": line, "count": 3 }), "spacing"),
        (json!({ "ids": [row], "along": line, "quarters": 7 }), "between 0 and 3"),
    ] {
        let error = tools.call("scatter", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    assert_eq!(session.lock().revision(), revision);
    // The original and several rows at once still make new ones.
    for ids in [json!([1]), json!([1, row])] {
        let new = call(&mut tools, "scatter", json!({ "ids": ids, "along": line }));
        assert_ne!(new["objects"][0]["id"], row);
    }
}
