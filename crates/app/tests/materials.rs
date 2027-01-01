//! Ready-made surfaces, lighting and the turntable.

mod common;

use common::*;
use eframe::egui::{Role, vec2};
use egui_kittest::kittest::Queryable;
use polyonga::actions::Action;
use polyonga::dialogs::Dialog;
use polyonga::workspace::Workspace;
use polyonga_core::geometry::Shape;
use polyonga_core::{Finish, Lang, Object, Swatch};
use polyonga_render::Light;

/// A small red box behind a blue one, in the Color workspace with blue selected.
fn boxes(ui: &mut Ui) -> u16 {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let blue = session
        .edit(|doc| {
            for (name, color, z) in [("back", "red", 0.0), ("front", "blue", 1.6)] {
                let mut object = Object::new(name, Some(Shape::Box(Default::default())));
                object.colors = vec![doc.palette.resolve(color)?];
                object.transform.position.z = z;
                doc.add(object)?;
            }
            doc.palette.resolve("blue")
        })
        .unwrap();
    ui.state_mut().editor.frame(&session);
    drop(session);
    act(ui, Action::Enter(Workspace::Color));
    ui.state_mut().editor.swatch = blue;
    ui.run();
    blue
}

fn swatch(ui: &Ui, index: u16) -> Swatch {
    ui.state().shared.lock().doc().palette.get(index).clone()
}

#[test]
fn a_color_becomes_glass() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let blue = boxes(&mut ui);
    let before = ui.render().unwrap();
    click(&mut ui, "Cam");
    assert_eq!(swatch(&ui, blue).finish(), Some(Finish::Glass));
    assert_ne!(ui.render().unwrap().as_raw(), before.as_raw());
    ui.get_by_role_and_label(Role::SpinButton, "Opaklık %");
    shot(&mut ui, "glass");
    act(&mut ui, Action::Undo);
    assert!(swatch(&ui, blue).is_solid());
    act(&mut ui, Action::Finish(Finish::Metal));
    assert_eq!(swatch(&ui, blue).finish(), Some(Finish::Metal));
}

#[test]
fn the_light_changes_the_view_only() {
    let mut ui = open();
    boxes(&mut ui);
    let revision = ui.state().shared.lock().revision();
    for (name, light) in [("Studio", Light::Studio), ("Sunset", Light::Sunset), ("Night", Light::Night)] {
        click(&mut ui, name);
        assert_eq!(ui.state().editor.settings.light, light);
        shot(&mut ui, &format!("light_{}", light.id()));
    }
    assert_eq!(ui.state().shared.lock().revision(), revision);
}

#[test]
fn the_turntable_is_saved() {
    let mut ui = open();
    boxes(&mut ui);
    reach(&mut ui, "Turntable…");
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Picture(_))));
    ui.get_by_role_and_label(Role::SpinButton, "Seconds");
    shot(&mut ui, "turntable");
    // Only a few of the 96 pictures are made at once, so the window stays alive.
    ui.get_by_role_and_label(Role::Button, "Save").click();
    ui.step();
    ui.step();
    ui.get_by_role_and_label(Role::Button, "Cancel").click();
    ui.step();
    ui.run();
    assert!(ui.state().editor.dialog.is_none() && ui.state().editor.files.is_empty());

    // Without the file dialog of the system, which would wait for a person.
    let mut dialog = polyonga::picture::PictureDialog::turntable(ui.state().editor.camera, Light::Day);
    dialog.set_directions(1, 64);
    let shared = ui.state().shared.clone();
    let png = ui.state_mut().picture(&dialog, &shared.lock()).unwrap();
    assert_eq!(png.windows(4).filter(|w| *w == b"fcTL").count(), 4 * 24);
}

#[test]
fn materials_fit_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    boxes(&mut ui);
    shot(&mut ui, "small_glass");
    let list = ui.get_by_role_and_label(Role::ComboBox, "Işık").rect();
    let pick = ui.get_by_role_and_label(Role::Button, "Renk al").rect();
    let title = ui.get_by_label("Seçili renk").rect();
    assert!(pick.right() < list.left() && list.right() < title.left(), "{pick} {list} {title}");
}
