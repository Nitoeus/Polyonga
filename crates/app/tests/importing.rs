//! Adding GLB and FBX models with skeletons and pictures to a project.

mod common;

use common::*;
use eframe::egui::vec2;
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::files;
use polyonga::workspace::Workspace;
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::image::Image;
use polyonga_core::{Document, Evaluator, Lang, Object, Pattern, Starter, Texture, Unwrap, project};
use polyonga_export::{Options, export};
use std::path::Path;

fn receive(ui: &mut Ui, path: &Path) {
    let shared = ui.state().shared.clone();
    files::receive(&mut ui.state_mut().editor, &mut shared.lock(), path.to_owned());
    ui.run();
}

#[test]
fn brings_people_with_their_clips() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let part = ui.state().editor.library.find("characters/person").unwrap().clone();
    let mut doc = Document::default();
    let root = doc.add_part(&part, Vec3::ZERO, Lang::En).unwrap();
    doc.add_rig(&[root], Template::Person, "model", &mut Evaluator::default()).unwrap();
    let unit = doc.rig_space(root).unit;
    doc.edit_rig(root, |rig| {
        [Starter::Walk, Starter::Jump].into_iter().try_for_each(|s| rig.add_starter(s, s.kind(), unit))
    })
    .unwrap();
    for kind in ["glb", "fbx"] {
        let path = data_dir().join(format!("walker.{kind}"));
        export(&doc, None, &path, Options { skeleton: true, ..Options::default() }).unwrap();

        receive(&mut ui, &path);
        let shared = ui.state().shared.clone();
        {
            let session = shared.lock();
            assert_eq!(session.selection.len(), 1);
            let rig = session.doc().get(session.selection[0]).unwrap().rig.clone().unwrap();
            assert_eq!(rig.clips().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["walk", "jump"]);
        }
        act(&mut ui, Action::Enter(Workspace::Animate));
        ui.state_mut().editor.animating.seek(8.0);
        ui.run();
        shot(&mut ui, &format!("import_clip_{kind}"));
        // One step back removes everything that came with the file.
        act(&mut ui, Action::Undo);
        assert_eq!(object_count(&ui), 0);
    }
}
#[test]
fn tells_what_was_left_out() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let mut image = Image::new(64, 64);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let is_dark = (i % 64 / 16 + i / 64 / 16) % 2 == 0;
        *pixel = if is_dark { [150, 90, 40, 255] } else { [225, 170, 95, 255] };
    }
    let mut doc = Document::default();
    let id = doc.add(Object::new("crate", Some(Shape::Box(Default::default())))).unwrap();
    let picture = doc.add_image("wood", image.clone());
    doc.unwrap_object(id, Unwrap::default()).unwrap();
    doc.set_texture(id, Some(Texture::new(Pattern::Image(picture)))).unwrap();
    let path = data_dir().join("crate.glb");
    export(&doc, None, &path, Options::default()).unwrap();
    receive(&mut ui, &path);
    act(&mut ui, Action::Enter(Workspace::Color));
    shot(&mut ui, "import_picture");

    // The start of the picture says that it is a JPEG, but the rest is not.
    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes.windows(4).position(|w| w == b"\x89PNG").unwrap();
    bytes[at..at + 4].copy_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0]);
    let photo = data_dir().join("photo.glb");
    std::fs::write(&photo, bytes).unwrap();
    receive(&mut ui, &photo);
    ui.get_by_label_contains("resimler okunamad\u{131}");
    shot(&mut ui, "import_note");
    assert_eq!(object_count(&ui), 2);

    // What was imported is saved like everything else.
    let shared = ui.state().shared.clone();
    let saved = data_dir().join("imported.polyonga");
    files::save(&mut ui.state_mut().editor, &shared, &saved, None).unwrap();
    assert_eq!(project::load(&saved).unwrap().objects(), shared.lock().doc().objects());

    std::fs::write(&photo, b"glTF is not all").unwrap();
    receive(&mut ui, &photo);
    assert_eq!(object_count(&ui), 2, "a broken file changes nothing");
}
