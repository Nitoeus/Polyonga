//! Baking objects into one with a single picture.

mod common;

use common::*;
use eframe::egui::{Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga_core::geometry::Shape;
use polyonga_core::{Lang, Object};
use std::time::{Duration, Instant};

/// A cube and a ball on a floor, all of them selected.
fn build(ui: &mut Ui) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let ids = session.edit(|doc| {
        [
            ("box", "white", Vec3::ZERO, Vec3::new(3.0, 0.1, 2.4)),
            ("box", "red", Vec3::new(-0.6, 0.1, 0.0), Vec3::ONE),
            ("sphere", "blue", Vec3::new(0.6, 0.1, 0.2), Vec3::ONE),
        ]
        .into_iter()
        .map(|(kind, color, position, scale)| {
            let mut object = Object::new(kind, Shape::all().into_iter().find(|s| s.kind() == kind));
            object.colors = vec![doc.palette.resolve(color)?];
            (object.transform.position, object.transform.scale) = (position, scale);
            object.smooth = if kind == "box" { 0.0 } else { 50.0 };
            doc.add(object)
        })
        .collect::<Result<Vec<_>, _>>()
    });
    session.selection = ids.unwrap();
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
}

fn wait(ui: &mut Ui) {
    let start = Instant::now();
    while ui.state().editor.baking.is_some() {
        assert!(start.elapsed() < Duration::from_secs(120), "baking does not end");
        std::thread::sleep(Duration::from_millis(20));
        ui.step();
    }
    ui.run();
}

#[test]
fn a_selection_becomes_one_object() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    build(&mut ui);
    act(&mut ui, Action::ToggleUvView);
    shot(&mut ui, "bake_before");
    click(&mut ui, "Tek dokuya pişir…");
    shot(&mut ui, "bake_panel");
    ui.state_mut().editor.uv.bake.size = 512;
    ui.run();
    ui.get_by_role_and_label(Role::Button, "Pişir").click();
    ui.step();
    ui.step();
    shot(&mut ui, "bake_running");
    wait(&mut ui);
    shot(&mut ui, "bake_after");
    let shared = ui.state().shared.clone();
    {
        let session = shared.lock();
        let shown: Vec<_> = session.doc().objects().iter().filter(|o| o.visible).collect();
        assert_eq!((shown.len(), shown[0].name.as_str()), (1, "Pişmiş model"));
        assert_eq!(session.selection, [shown[0].id]);
    }
    act(&mut ui, Action::Undo);
    let session = shared.lock();
    assert_eq!(session.doc().objects().iter().filter(|o| o.visible).count(), 3);
}

#[test]
fn baking_can_be_given_up() {
    let mut ui = open();
    build(&mut ui);
    let shared = ui.state().shared.clone();
    act(&mut ui, Action::ToggleBaking);
    ui.state_mut().editor.uv.bake.size = 2048;
    ui.run();
    ui.get_by_role_and_label(Role::Button, "Bake").click();
    ui.step();
    ui.step();
    assert!(ui.state().editor.baking.as_ref().is_some_and(|b| b.progress().is_some()));
    act(&mut ui, Action::ToggleBaking);
    assert!(ui.state().editor.baking.is_none());
    assert_eq!(shared.lock().doc().objects().len(), 3);

    // A change meanwhile is not lost, and the result does not fit any more.
    act(&mut ui, Action::ToggleBaking);
    ui.state_mut().editor.uv.bake.size = 512;
    ui.run();
    ui.get_by_role_and_label(Role::Button, "Bake").click();
    ui.step();
    ui.step();
    shared.lock().edit(|doc| doc.add(Object::new("new", None))).unwrap();
    let start = Instant::now();
    while ui.state().editor.baking.as_ref().is_some_and(|b| b.progress().is_some()) {
        assert!(start.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(20));
        ui.step();
    }
    ui.run();
    ui.get_by_label_contains("project changed while baking");
    assert_eq!(shared.lock().doc().objects().len(), 4);
}

#[test]
fn baking_fits_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    build(&mut ui);
    act(&mut ui, Action::ToggleBaking);
    shot(&mut ui, "small_bake");
    let button = ui.get_by_role_and_label(Role::Button, "Pişir").rect();
    assert!(button.right() < 800.0 && button.bottom() < 540.0, "{button:?}");
}
