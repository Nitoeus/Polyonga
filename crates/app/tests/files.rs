//! Projects, pictures and recovery.

mod common;

use common::*;
use eframe::egui::Key;
use eframe::egui::Modifiers;
use egui_kittest::kittest::Queryable;
use polyonga::dialogs::{Dialog, Next};
use polyonga::files;
use polyonga::picture::PictureDialog;
use polyonga::recovery::Recovery;
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Object, Pattern, Texture};
use polyonga_export::{Engine, Options, Package};

fn add(ui: &mut Ui, name: &str) {
    let object = Object::new(name, Some(Shape::all().remove(0)));
    ui.state().shared.lock().edit(|doc| doc.add(object)).unwrap();
    ui.run();
}

#[test]
fn saves_and_opens_projects() {
    let mut ui = open();
    add(&mut ui, "one");
    let path = data_dir().join("scene.polyonga");
    let shared = ui.state().shared.clone();
    let editor = &mut ui.state_mut().editor;
    files::save(editor, &shared, &path, Some(Next::New)).unwrap();
    assert!(shared.lock().doc().is_empty(), "continues after saving");
    files::open(editor, &shared, &path).unwrap();
    assert_eq!(shared.lock().doc().objects()[0].name, "one");
    assert!(!shared.lock().is_dirty());

    // Ctrl+S needs no dialog, because the file is known.
    add(&mut ui, "two");
    assert!(shared.lock().is_dirty());
    ui.key_press_modifiers(Modifiers::COMMAND, Key::S);
    ui.run();
    assert!(!shared.lock().is_dirty());
    assert!(std::fs::read_to_string(&path).unwrap().contains("two"));

    std::fs::write(&path, "{ broken").unwrap();
    assert!(files::open(&mut ui.state_mut().editor, &shared, &path).is_err());
    assert_eq!(shared.lock().doc().objects().len(), 2, "a broken file changes nothing");
}

#[test]
fn receives_dropped_files() {
    let mut ui = open();
    add(&mut ui, "one");
    let shared = ui.state().shared.clone();
    let project = data_dir().join("dropped.polyonga");
    files::save(&mut ui.state_mut().editor, &shared, &project, None).unwrap();
    assert_eq!(ui.state().editor.settings.recent[0], project);
    let model = data_dir().join("dropped.obj");
    polyonga_export::export(shared.lock().doc(), None, &model, Default::default()).unwrap();
    let receive = |ui: &mut Ui, path: &std::path::Path| {
        files::receive(&mut ui.state_mut().editor, &mut shared.lock(), path.to_owned());
        ui.run();
    };
    receive(&mut ui, &model);
    assert_eq!(object_count(&ui), 2, "a model is added to the project");
    assert_eq!(shared.lock().selection.len(), 1);
    receive(&mut ui, &project);
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Unsaved(Next::Open(Some(_))))));
    click(&mut ui, "Don't save");
    assert_eq!(object_count(&ui), 1);

    std::fs::remove_file(&project).unwrap();
    receive(&mut ui, &project);
    assert!(!ui.state().editor.settings.recent.contains(&project), "missing files leave the menu");
}

#[test]
fn recovers_lost_work() {
    let mut ui = open();
    add(&mut ui, "lost");
    let doc = ui.state().shared.lock().doc().clone();
    let file = data_dir().join("recovery.polyonga");
    polyonga_core::project::save(&doc, &file).unwrap();
    let shared = ui.state().shared.clone();
    shared.lock().open(Default::default(), None);
    Recovery::offer(&mut ui.state_mut().editor);
    ui.run();
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Recover(_))));
    ui.key_press(Key::Escape);
    ui.run();
    assert!(ui.state().editor.dialog.is_some(), "needs a decision");
    click(&mut ui, "Recover");
    assert_eq!(shared.lock().doc().objects()[0].name, "lost");
    assert!(shared.lock().is_dirty());
    assert!(file.exists(), "kept until the work is saved");
    files::save(&mut ui.state_mut().editor, &shared, &data_dir().join("saved.polyonga"), None).unwrap();
    assert!(!file.exists());
}

#[test]
fn exports_for_game_engines() {
    let mut ui = open();
    add(&mut ui, "one");
    add(&mut ui, "two");
    let shared = ui.state().shared.clone();
    let first = shared.lock().doc().objects()[0].id;
    shared.lock().selection = vec![first];
    ui.run();
    click(&mut ui, "Export");
    click(&mut ui, "GLB for game engines…");
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Model(_))));
    click(&mut ui, "Unity");
    let options = ui.state().editor.settings.export;
    assert_eq!(options, Options::preset(Engine::Unity));
    ui.get_by_label("Collision shapes: 2");
    click(&mut ui, "LOD1");
    click(&mut ui, "LOD2");
    click(&mut ui, "One collision shape per part");
    ui.get_by_label("Collision shapes: 1");
    click(&mut ui, "Only the selection");
    click(&mut ui, "Hull");

    let path = data_dir().join("game.glb");
    let dialog = ui.state_mut().editor.dialog.take();
    let Some(Dialog::Model(dialog)) = dialog else { panic!("the window is open") };
    let package = dialog.package().unwrap();
    std::fs::write(data_dir().join("game_LOD2.glb"), "mine").unwrap();
    let editor = &mut ui.state_mut().editor;
    assert!(files::save_model(editor, package, &path).unwrap_err().contains("game_LOD2.glb"));
    assert!(!path.exists(), "nothing is written over a file that nobody was asked about");
    std::fs::remove_file(data_dir().join("game_LOD2.glb")).unwrap();
    files::save_model(editor, package, &path).unwrap();
    assert!(path.exists() && data_dir().join("game_LOD2.glb").exists());
}

#[test]
fn exports_the_same_as_fbx() {
    let mut ui = open();
    add(&mut ui, "one");
    click(&mut ui, "Export");
    click(&mut ui, "FBX for Unity, Unreal and Maya…");
    ui.get_by_label("FBX file");
    click(&mut ui, "Unity");
    ui.get_by_label_contains("next to the file");
    click(&mut ui, "LOD1");
    shot(&mut ui, "export_fbx");
    let dialog = ui.state_mut().editor.dialog.take();
    let Some(Dialog::Model(dialog)) = dialog else { panic!("the window is open") };
    let path = data_dir().join("game.fbx");
    files::save_model(&mut ui.state_mut().editor, dialog.package().unwrap(), &path).unwrap();
    for name in ["game.fbx", "game_LOD1.fbx"] {
        let file = std::fs::read(data_dir().join(name)).unwrap();
        assert!(file.starts_with(b"Kaydara FBX Binary"), "{name}");
    }
}

#[test]
fn pictures_for_unity_do_not_replace_other_files() {
    let mut ui = open();
    add(&mut ui, "one");
    let shared = ui.state().shared.clone();
    let green = Image { width: 2, height: 2, rgba: [0, 200, 0, 255].repeat(4) };
    shared
        .lock()
        .edit(|doc| {
            let id = doc.objects()[0].id;
            doc.unwrap_object(id, Default::default())?;
            let image = doc.add_image("wall", green.clone());
            doc.set_texture(id, Some(Texture::new(Pattern::Image(image))))
        })
        .unwrap();
    let package = Package::new(shared.lock().doc(), None, Options::preset(Engine::Unity)).unwrap();
    let (path, picture) = (data_dir().join("crate.fbx"), data_dir().join("crate_wall.png"));
    std::fs::write(&picture, "mine").unwrap();
    let editor = &mut ui.state_mut().editor;
    assert!(files::save_model(editor, &package, &path).unwrap_err().contains("crate_wall.png"));
    assert!(!path.exists() && std::fs::read(&picture).unwrap() == b"mine");
    // The same picture, such as one that Unity took out of an older file, is not in the way.
    std::fs::write(&picture, green.to_png().unwrap()).unwrap();
    files::save_model(editor, &package, &path).unwrap();
    assert!(path.exists());
    // One that somebody changed since then is not replaced, even together with the model.
    std::fs::write(&picture, "changed").unwrap();
    assert!(files::save_model(editor, &package, &path).unwrap_err().contains("crate_wall.png"));
    assert_eq!(std::fs::read(&picture).unwrap(), b"changed");
}

#[test]
fn renders_sprites() {
    let mut ui = open();
    let shared = ui.state().shared.clone();
    let tree = {
        let kits = &ui.state().editor.library.kits;
        kits.iter().find(|k| k.id == "nature").unwrap().parts[0].clone()
    };
    shared.lock().edit(|doc| doc.add_part(&tree, glam::Vec3::ZERO, polyonga_core::Lang::En)).unwrap();
    let mut picture = PictureDialog::new(ui.state().editor.camera, Default::default());
    picture.set_directions(8, 128);
    let session = shared.lock();
    let png = ui.state_mut().picture(&picture, &session).unwrap();
    let decoder = png::Decoder::new(std::io::Cursor::new(&png));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (8 * 128, 128));
    assert_eq!(pixels[3], 0, "the background is transparent");
    let covered = pixels.chunks(4).filter(|p| p[3] == 255).count();
    assert!(covered > 8 * 1500, "{covered} opaque pixels");
    if let Some(dir) = std::env::var_os("POLYONGA_SHOTS") {
        std::fs::write(std::path::Path::new(&dir).join("sprites.png"), png).unwrap();
    }
}
