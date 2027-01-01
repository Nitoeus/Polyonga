//! The page about surfaces and pictures in the Color workspace.

mod common;

use common::*;
use eframe::egui::{Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::files::{FileTask, run};
use polyonga::workspace::Workspace;
use polyonga_core::geometry::Shape;
use polyonga_core::image::Image;
use polyonga_core::{Lang, Object, Pattern, Texture};
use std::path::PathBuf;

fn shape(kind: &str) -> Shape {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap()
}

/// Shapes next to each other, all of them selected.
fn add(ui: &mut Ui, kinds: &[&str]) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let ids = session
        .edit(|doc| {
            kinds
                .iter()
                .enumerate()
                .map(|(i, kind)| {
                    let mut object = Object::new(*kind, Some(shape(kind)));
                    object.transform.position = Vec3::X * 1.4 * i as f32;
                    object.smooth = if matches!(*kind, "box") { 0.0 } else { 50.0 };
                    doc.add(object)
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .unwrap();
    session.selection = ids;
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
}

fn texture(ui: &Ui) -> Option<Texture> {
    ui.state().shared.lock().doc().objects()[0].texture
}

fn is_flat(ui: &Ui) -> bool {
    ui.state().shared.lock().doc().objects()[0].unwrap.is_some()
}

/// Bricks with see-through joints.
fn bricks() -> PathBuf {
    let (width, height) = (256u32, 256u32);
    let mut image = Image::new(width, height);
    for (i, pixel) in image.rgba.chunks_mut(4).enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let shift = if y / 32 % 2 == 0 { 0 } else { 32 };
        if (x + shift) % 64 > 4 && y % 32 > 4 {
            pixel.copy_from_slice(&[176, 74 + ((x + shift) / 64 * 7 % 20) as u8, 52, 255]);
        }
    }
    let path = data_dir().join("bricks.png");
    std::fs::write(&path, image.to_png().unwrap()).unwrap();
    path
}

fn put(ui: &mut Ui, path: PathBuf) {
    let shared = ui.state().shared.clone();
    run(&mut ui.state_mut().editor, &shared, FileTask::Texture(Some(path)));
    ui.run();
}

#[test]
fn one_click_lays_a_shape_flat() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    add(&mut ui, &["cylinder"]);
    act(&mut ui, Action::Enter(Workspace::Color));
    click(&mut ui, "Resim kapla");
    assert!(ui.query_by_label("UV view").is_none(), "the model keeps the whole view");
    assert_eq!(ui.state().editor.tool, Tool::Select, "clicks select instead of painting");
    shot(&mut ui, "uv_start");
    click(&mut ui, "Otomatik aç");
    assert!(is_flat(&ui));
    ui.get_by_label_contains("3 parça · çakışma yok");
    let (model, flat) = (ui.get_by_label("3D view").rect(), ui.get_by_label("UV view").rect());
    assert!(model.right() < flat.left() && flat.width() > 200.0, "{model} {flat}");
    click(&mut ui, "Dama");
    assert_eq!(texture(&ui).unwrap().pattern, Pattern::Checker);
    shot(&mut ui, "uv_checker");

    ui.get_by_role_and_label(Role::Button, "Model + UV");
    act(&mut ui, Action::ToggleUvView);
    assert!(ui.query_by_label("UV view").is_none());
    assert!(ui.get_by_label("3D view").rect().width() > model.width() * 1.5);
    click(&mut ui, "Yok");
    assert_eq!(texture(&ui), None);
    click(&mut ui, "Açılımı kaldır");
    assert!(!is_flat(&ui));
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Undo);
    assert_eq!(texture(&ui).unwrap().pattern, Pattern::Checker);

    // The other page and the other workspace have the whole view.
    act(&mut ui, Action::ToggleUvView);
    assert!(ui.query_by_label("UV view").is_some());
    click(&mut ui, "Parçayı renklendir");
    assert!(ui.query_by_label("UV view").is_none());
}

#[test]
fn stretched_places_are_visible() {
    let mut ui = open();
    add(&mut ui, &["torus"]);
    act(&mut ui, Action::Unwrap);
    assert_eq!(ui.state().editor.workspace, Workspace::Color);
    shot(&mut ui, "uv_stretch");
    let green = ui.render().unwrap();
    // A large angle leaves fewer pieces, which have to be stretched more.
    let shared = ui.state().shared.clone();
    shared
        .lock()
        .edit(|doc| {
            let id = doc.objects()[0].id;
            doc.unwrap_object(id, polyonga_core::Unwrap { angle: 85.0, gap: 4.0 })
        })
        .unwrap();
    ui.run();
    shot(&mut ui, "uv_stretch_85");
    assert_ne!(green.as_raw(), ui.render().unwrap().as_raw());
}

#[test]
fn pictures_cover_every_selected_shape() {
    let mut ui = open();
    add(&mut ui, &["box", "cylinder", "sphere"]);
    act(&mut ui, Action::Enter(Workspace::Color));
    ui.state_mut().editor.open_uv(true);
    ui.run();
    let before = ui.render().unwrap();
    put(&mut ui, bricks());
    {
        let session = ui.state().shared.lock();
        assert!(session.doc().objects().iter().all(|o| o.texture.is_some() && o.unwrap.is_some()));
        assert_eq!(session.doc().images().len(), 1);
    }
    ui.get_by_label("bricks · 256 × 256");
    ui.get_by_role_and_label(Role::SpinButton, "Repeat");
    assert_ne!(before.as_raw(), ui.render().unwrap().as_raw());
    ui.state_mut().editor.toasts = Default::default();
    shot(&mut ui, "uv_picture");
    act(&mut ui, Action::Undo);
    assert!(texture(&ui).is_none() && !is_flat(&ui), "one step for everything");

    // Without a selection there is nothing to put it on.
    act(&mut ui, Action::Deselect);
    put(&mut ui, bricks());
    assert!(ui.state().shared.lock().doc().images().is_empty());
    let broken = data_dir().join("broken.png");
    std::fs::write(&broken, b"no picture").unwrap();
    act(&mut ui, Action::SelectAll);
    put(&mut ui, broken);
    assert!(texture(&ui).is_none());
}

#[test]
fn the_page_fits_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    add(&mut ui, &["box"]);
    act(&mut ui, Action::Unwrap);
    act(&mut ui, Action::Texture(Some(Pattern::Checker)));
    shot(&mut ui, "small_uv");
    let (model, flat) = (ui.get_by_label("3D view").rect(), ui.get_by_label("UV view").rect());
    assert!(model.bottom() < flat.top() && model.height() > 150.0, "{model} {flat}");
    let button = ui.get_by_role_and_label(Role::Button, "Model + UV").rect();
    assert!(model.contains_rect(button), "{model} {button}");
}

#[test]
fn strokes_keep_the_picture() {
    let mut ui = open();
    add(&mut ui, &["sphere"]);
    act(&mut ui, Action::Texture(Some(Pattern::Checker)));
    act(&mut ui, Action::ToggleSculpt);
    let shared = ui.state().shared.clone();
    let before = ui.state_mut().editor.scene(&shared.lock())[0].mesh.uvs.clone().unwrap();
    let (from, to) = (in_view(&ui, 0.45, 0.5), in_view(&ui, 0.55, 0.5));
    drag(&mut ui, from, to);
    let after = ui.state_mut().editor.scene(&shared.lock())[0].mesh.uvs.clone().unwrap();
    assert_ne!(before, after, "the new shape is laid flat again");
    shot(&mut ui, "uv_sculpt");
    // Messages disappear after some seconds, which would count as a difference.
    ui.state_mut().editor.toasts = Default::default();
    ui.run();
    // The graphics card shows the same as after loading the project.
    let shown = ui.render().unwrap();
    act(&mut ui, Action::ToggleSculpt);
    act(&mut ui, Action::ToggleSculpt);
    let fresh = ui.render().unwrap();
    let different = shown.pixels().zip(fresh.pixels()).filter(|(a, b)| a != b).count();
    assert!(different < 50, "{different} pixels differ");
}
