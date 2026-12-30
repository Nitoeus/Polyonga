//! Parts that an AI saves, and kits that it adds.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::library::Library;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn parts_are_saved_and_kits_added() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ai-parts");
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    // SAFETY: this is the only test of this process, and no other thread runs yet.
    unsafe { std::env::set_var("POLYONGA_DATA_DIR", &folder) };
    // As in the window of the editor.
    let mut open = Library::load();
    assert!(!open.refresh());

    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("no pictures here".into()));
    tools.call("add_objects", json!({ "objects": [{ "name": "a", "shape": { "type": "cone" } }] })).unwrap_err();
    let lamp = json!({ "name": "lamp", "shape": { "type": "sphere" }, "position": [3, 1, 0] });
    tools.call("add_objects", json!({ "objects": [lamp] })).unwrap();
    let args = json!({ "ids": [1], "kit": "My Kit", "name": "Lamp" });
    assert_eq!(tools.call("save_part", args.clone()).unwrap().text, "saved as my_kit/lamp");
    assert!(open.refresh() && open.find("my_kit/lamp").is_some(), "the editor notices the new part");
    assert!(!open.refresh());
    let error = tools.call("save_part", args.clone()).unwrap_err();
    assert!(error.contains("already exists"), "{error}");
    let mut again = args;
    again["overwrite"] = json!(true);
    tools.call("save_part", again).unwrap();
    for wrong in [json!({ "ids": [9], "kit": "k", "name": "n" }), json!({ "ids": [1], "kit": "nature", "name": "n" })] {
        assert!(tools.call("save_part", wrong.clone()).is_err(), "{wrong}");
    }
    assert!(tools.call("get_catalog", json!({})).unwrap().text.contains("\"my_kit\":[\"lamp\"]"));
    tools.call("add_part", json!({ "part": "my_kit/lamp" })).unwrap();

    // The kit as a file from somebody else.
    let text = std::fs::read_to_string(folder.join("kits/my_kit.json")).unwrap();
    let file = folder.join("other.json");
    std::fs::write(&file, text.replace("my_kit", "other_kit")).unwrap();
    let count = session.lock().doc().objects().len();
    assert_eq!(tools.call("import_model", json!({ "path": file })).unwrap().text, "added the parts other_kit/lamp");
    assert!(tools.call("import_model", json!({ "path": file })).unwrap_err().contains("already exists"));
    assert_eq!(session.lock().doc().objects().len(), count, "a kit adds nothing to the project");
    tools.call("add_part", json!({ "part": "other_kit/lamp" })).unwrap();
}
