//! Models of other programs in the project, as an assistant adds them.

use polyonga_ai::{SharedSession, Toolbox};
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Document, Object, Pattern, Texture, Unwrap};
use polyonga_export::{Options, export};
use serde_json::{Value, json};

#[test]
fn imports_fbx_files() {
    let mut doc = Document::default();
    doc.add(Object::new("crate", Some(Shape::Box(Default::default())))).unwrap();
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("import-tool.fbx");
    export(&doc, None, &path, Options::default()).unwrap();
    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("not needed".into()));
    tools.call("import_model", json!({ "path": path })).unwrap();
    assert_eq!(session.lock().doc().objects()[0].name, "crate");
}

#[test]
fn imports_glb_files_and_says_what_is_missing() {
    let mut doc = Document::default();
    let id = doc.add(Object::new("crate", Some(Shape::Box(Default::default())))).unwrap();
    let mut image = Image::new(4, 4);
    image.rgba.fill(200);
    let picture = doc.add_image("wood", image);
    doc.unwrap_object(id, Unwrap::default()).unwrap();
    doc.set_texture(id, Some(Texture::new(Pattern::Image(picture)))).unwrap();
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("import-tool.glb");
    export(&doc, None, &path, Options::default()).unwrap();

    let session = SharedSession::default();
    let mut tools = Toolbox::new(session.clone(), || Err("not needed".into()));
    let mut import = || {
        let out = tools.call("import_model", json!({ "path": path }))?;
        serde_json::from_str::<Value>(&out.text).map_err(|e| e.to_string())
    };
    let report = import().unwrap();
    assert_eq!(report["objects"][0]["name"], "crate");

    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes.windows(4).position(|w| w == b"\x89PNG").unwrap();
    bytes[at..at + 4].copy_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0]);
    std::fs::write(&path, bytes).unwrap();
    let report = import().unwrap();
    assert!(report["notes"].to_string().contains("could not be read"), "{report}");
    assert_eq!(session.lock().doc().objects().len(), 2);

    std::fs::write(&path, b"glTF").unwrap();
    assert!(import().is_err());
    assert_eq!(session.lock().doc().objects().len(), 2);
}
