//! Holes and sliding edges as an AI makes them.

use polyonga_ai::{SharedSession, Toolbox};
use serde_json::{Value, json};

fn toolbox() -> (Toolbox, SharedSession) {
    let session = SharedSession::default();
    (Toolbox::new(session.clone(), || Err("nothing is drawn here".into())), session)
}

fn call(tools: &mut Toolbox, name: &str, args: Value) -> Value {
    let out = tools.call(name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&out.text).unwrap_or(Value::String(out.text))
}

fn wall(tools: &mut Toolbox, size: [f32; 3]) {
    let shape = json!({ "type": "box", "size": size });
    call(tools, "add_objects", json!({ "objects": [{ "name": "wall", "shape": shape, "position": [1, 0, 0] }] }));
}

#[test]
fn cuts_doors_and_windows() {
    let (mut tools, session) = toolbox();
    wall(&mut tools, [4.0, 2.6, 0.2]);
    call(&mut tools, "cut_hole", json!({ "target": 1, "kind": "door", "at": [0, 1.2, 0.1] }));
    let window = json!({
        "target": 1, "kind": "window", "at": [2, 1.2, 0.1], "width": 1, "height": 0.8, "above_bottom": 1, "depth": 0.05
    });
    call(&mut tools, "cut_hole", window);
    let session = session.lock();
    let names: Vec<_> = session.doc().objects().iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["wall", "door", "window"]);
    let volume = polyonga_core::Evaluator::default().object(session.doc(), polyonga_core::ObjectId(1)).mesh.volume();
    let expected = 4.0 * 2.6 * 0.2 - 0.9 * 2.0 * 0.2 - 0.8 * 0.05;
    assert!((volume - expected).abs() < 1e-3, "{volume} {expected}");
}

#[test]
fn tells_what_is_wrong_with_a_hole() {
    let (mut tools, _) = toolbox();
    wall(&mut tools, [1.0, 1.0, 0.2]);
    let mut error = |args: Value| tools.call("cut_hole", args).unwrap_err();
    let large = error(json!({ "target": 1, "kind": "window", "at": [1, 0.5, 0.1], "width": 3 }));
    assert!(large.contains("1.00 m wide"), "{large}");
    let missing = error(json!({ "target": 7, "kind": "door", "at": [0, 0, 0] }));
    assert!(missing.contains("does not exist"), "{missing}");
    let thin = error(json!({ "target": 1, "kind": "door", "at": [0, 0, 0], "width": 0 }));
    assert!(thin.contains("width"), "{thin}");
}

#[test]
fn slides_edges() {
    let (mut tools, session) = toolbox();
    wall(&mut tools, [1.0, 1.0, 1.0]);
    call(
        &mut tools,
        "edit_mesh",
        json!({ "id": 1, "ops": [{ "op": "slide_edges", "edges": [[0, 1]], "position": 0.5 }] }),
    );
    let doc = session.lock().doc().clone();
    let Some(polyonga_core::geometry::Shape::Mesh(mesh)) = &doc.objects()[0].shape else { panic!("not a mesh") };
    assert!(mesh.positions.iter().any(|p| [p.x, p.y, p.z].iter().any(|v| v.abs() < 1e-4 || (v - 0.5).abs() < 1e-4)));
    let args = json!({ "id": 1, "ops": [{ "op": "slide_edges", "edges": [[0, 1]], "position": 2 }] });
    let error = tools.call("edit_mesh", args).unwrap_err();
    assert!(error.contains("between -0.95 and 0.95"), "{error}");
}
