//! Example projects, as an assistant opens them.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::{Example, Object};
use serde_json::json;

#[test]
fn opens_examples_and_keeps_unsaved_work() {
    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("not needed".into()));
    for example in Example::all() {
        tools.call("open_project", json!({ "example": example.id })).unwrap();
        let project = session.lock();
        assert!(!project.doc().is_empty() && !project.is_dirty() && project.path.is_none(), "{}", example.id);
    }
    let error = |tools: &mut Toolbox, args| tools.call("open_project", args).map(|_| ()).unwrap_err();
    let unknown = error(&mut tools, json!({ "example": "castle" }));
    assert!(Example::all().iter().all(|e| unknown.contains(e.id.as_str())), "{unknown}");
    for args in [json!({}), json!({ "example": "village", "path": "C:\\a.polyonga" })] {
        let problem = error(&mut tools, args);
        assert!(problem.contains("either a path or an example"), "{problem}");
    }
    session.lock().edit(|doc| doc.add(Object::new("mine", None))).unwrap();
    assert!(error(&mut tools, json!({ "example": "village" })).contains("unsaved changes"));
    tools.call("open_project", json!({ "example": "village", "discard_changes": true })).unwrap();
}
