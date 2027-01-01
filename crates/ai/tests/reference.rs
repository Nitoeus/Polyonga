//! Pictures to model after, as an assistant shows them.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::Side;
use polyonga_core::image::Image;
use serde_json::{Value, json};

#[test]
fn shows_a_picture_to_model_after() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("plan.png");
    std::fs::write(&path, Image::new(20, 10).to_png().unwrap()).unwrap();
    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("not needed".into()));
    let mut call = |args: Value| tools.call("set_reference", args).map(|out| out.text);

    assert!(call(json!({ "view": "top", "height": 2 })).unwrap_err().contains("no picture"));
    assert!(call(json!({ "view": "top", "path": "plan.png" })).unwrap_err().contains("absolute"));
    let shown = call(json!({ "view": "top", "path": path, "height": 3, "center": [1, 2] })).unwrap();
    let shown: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(shown, json!({ "view": "top", "size": [6, 3], "center": [1, 2] }));
    call(json!({ "view": "top", "opacity": 0.25 })).unwrap();
    assert_eq!(session.lock().doc().reference(Side::Top).unwrap().opacity, 0.25);
    call(json!({ "view": "top", "remove": true })).unwrap();
    assert!(session.lock().doc().references().is_empty());
}
