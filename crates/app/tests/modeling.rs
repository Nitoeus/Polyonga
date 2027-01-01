//! Models with the mouse, the way a person does.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::mesh_edit::Element;
use polyonga_core::geometry::{BooleanOp, Shape};

fn shapes_tab(ui: &mut Ui) {
    show_shapes(ui);
    ui.run();
}

fn place_box(ui: &mut Ui, x: f32, y: f32) {
    shapes_tab(ui);
    click(ui, "Box");
    let pos = in_view(ui, x, y);
    click_at(ui, pos);
}

fn act(ui: &mut Ui, action: Action) {
    ui.state_mut().editor.act(action);
    ui.run();
}

#[test]
fn places_moves_and_undoes() {
    let mut ui = open();
    place_box(&mut ui, 0.5, 0.6);
    assert_eq!(object_count(&ui), 1);
    let position = |ui: &Ui| {
        let shared = &ui.state().shared;
        let session = shared.lock();
        let id = session.selection[0];
        session.doc().get(id).unwrap().transform.position
    };
    let before = position(&ui);
    assert!(before.y.abs() < 1e-4, "rests on the ground: {before}");
    assert!((before.x / 0.25).fract().abs() < 1e-3, "snaps to the grid: {before}");
    shot(&mut ui, "placed");

    // Pulls the object itself over the ground.
    let (from, to) = (in_view(&ui, 0.42, 0.55), in_view(&ui, 0.62, 0.68));
    drag(&mut ui, from, to);
    let after = position(&ui);
    assert!(after.distance(before) > 0.2 && after.y.abs() < 1e-4, "moved from {before} to {after}");

    ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    ui.run();
    assert_eq!(position(&ui), before, "the whole drag is one undo step");
    ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    ui.run();
    assert_eq!(object_count(&ui), 0);
    ui.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    ui.run();
    assert_eq!(object_count(&ui), 1);
}

#[test]
fn selects_duplicates_groups_and_deletes() {
    let mut ui = open();
    place_box(&mut ui, 0.35, 0.6);
    place_box(&mut ui, 0.65, 0.6);
    assert_eq!(object_count(&ui), 2);
    let empty = in_view(&ui, 0.05, 0.12);
    click_at(&mut ui, empty);
    assert!(ui.state().shared.lock().selection.is_empty());
    let end = in_view(&ui, 0.97, 0.95);
    drag(&mut ui, empty, end);
    assert_eq!(ui.state().shared.lock().selection.len(), 2, "box selection");
    ui.key_press_modifiers(Modifiers::COMMAND, Key::G);
    ui.run();
    assert_eq!(object_count(&ui), 3);
    ui.key_press_modifiers(Modifiers::COMMAND, Key::D);
    ui.run();
    assert_eq!(object_count(&ui), 6);
    ui.key_press(Key::Delete);
    ui.run();
    assert_eq!(object_count(&ui), 3);
}

#[test]
fn copies_pastes_and_nudges() {
    let mut ui = open();
    place_box(&mut ui, 0.5, 0.6);
    let position = |ui: &Ui| {
        let session = ui.state().shared.lock();
        session.doc().get(session.selection[0]).unwrap().transform.position
    };
    let before = position(&ui);
    ui.event(Event::Copy);
    ui.run();
    let text = ui.state().editor.clipboard.clone();
    assert!(text.contains("polyonga"));
    ui.event(Event::Paste(text.clone()));
    ui.run();
    assert_eq!(object_count(&ui), 2);
    assert_eq!(position(&ui), before, "the copy is selected and at the same place");
    ui.event(Event::Paste("some text".into()));
    ui.run();
    assert_eq!(object_count(&ui), 2);

    ui.key_press(Key::Num1);
    ui.key_press(Key::ArrowRight);
    ui.key_press(Key::PageUp);
    ui.run();
    let step = ui.state().editor.settings.grid;
    assert!(position(&ui).abs_diff_eq(before + Vec3::new(step, step, 0.0), 1e-4), "{}", position(&ui));
    // Seen from the right, the other horizontal axis runs across the screen.
    ui.key_press(Key::Num3);
    ui.run();
    ui.key_press(Key::ArrowRight);
    ui.run();
    assert!(position(&ui).abs_diff_eq(before + Vec3::new(step, step, -step), 1e-4), "{}", position(&ui));

    ui.event(Event::Cut);
    ui.run();
    assert_eq!(object_count(&ui), 1);
}

#[test]
fn reaches_every_setting_of_a_shape() {
    let mut ui = open();
    place_box(&mut ui, 0.5, 0.6);
    shot(&mut ui, "shape_settings");
    // The last button of the panel can be scrolled to.
    reach(&mut ui, "Save as part");
    assert!(ui.state().editor.dialog.is_some());
}

#[test]
fn edits_faces() {
    let mut ui = open();
    place_box(&mut ui, 0.5, 0.6);
    act(&mut ui, Action::Frame);
    ui.key_press(Key::Tab);
    ui.run();
    assert!(ui.state().editor.mesh_edit.is_some());
    act(&mut ui, Action::SetElement(Element::Face));
    // From this camera the upper part of the box is its top face.
    let top = in_view(&ui, 0.5, 0.36);
    click_at(&mut ui, top);
    let faces = |ui: &Ui| ui.state().editor.mesh_edit.as_ref().unwrap().faces.len();
    assert_eq!(faces(&ui), 1);
    click(&mut ui, "Extrude");
    let count = |ui: &Ui| {
        let session = ui.state().shared.lock();
        let Some(Shape::Mesh(mesh)) = &session.doc().objects()[0].shape else { panic!("a mesh") };
        (mesh.faces.len(), mesh.positions.iter().map(|p| p.y).fold(0.0, f32::max))
    };
    let (extruded, height) = count(&ui);
    assert_eq!(extruded, 10);
    shot(&mut ui, "mesh");
    click(&mut ui, "Inset");
    assert_eq!(count(&ui).0, 14);
    // The next undo step only takes the inset back.
    ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    ui.run();
    assert_eq!(count(&ui), (extruded, height));
}

#[test]
fn cuts_shapes_and_paints() {
    let mut ui = open();
    place_box(&mut ui, 0.5, 0.6);
    let first = ui.state().shared.lock().selection[0];
    place_box(&mut ui, 0.5, 0.5);
    let second = ui.state().shared.lock().selection[0];
    assert_ne!(first, second);
    ui.state().shared.lock().selection = vec![first, second];
    act(&mut ui, Action::Boolean(BooleanOp::Union));
    assert_eq!(ui.state().shared.lock().doc().objects()[0].modifiers.len(), 1);
    act(&mut ui, Action::Undo);

    ui.state_mut().editor.tool = Tool::Paint;
    ui.state_mut().editor.swatch = 7;
    ui.state().shared.lock().selection.clear();
    let target = in_view(&ui, 0.5, 0.6);
    click_at(&mut ui, target);
    let painted = {
        let session = ui.state().shared.lock();
        session.doc().objects().iter().any(|o| o.colors.contains(&7))
    };
    assert!(painted);
}

#[test]
fn draws_an_outline() {
    let mut ui = open();
    shapes_tab(&mut ui);
    click(&mut ui, "Draw a shape");
    let area = ui.get_by_label("Drawing area").rect();
    for (x, y) in [(-120.0, 150.0), (120.0, 150.0), (60.0, -20.0), (-60.0, -20.0)] {
        click_at(&mut ui, area.center() + vec2(x, y));
    }
    assert_eq!(ui.state().editor.draw2d.as_ref().unwrap().points.len(), 4);
    shot(&mut ui, "draw");
    // Escape only leaves the number, and keeps the drawing.
    ui.get_by_role_and_label(Role::SpinButton, "Depth").click();
    ui.run();
    ui.event(Event::Text("7".into()));
    ui.run();
    ui.key_press(Key::Escape);
    ui.run();
    assert_eq!(ui.state().editor.draw2d.as_ref().unwrap().points.len(), 4);
    click(&mut ui, "Make 3D");
    let pos = in_view(&ui, 0.5, 0.6);
    click_at(&mut ui, pos);
    let session = ui.state().shared.lock();
    assert!(matches!(session.doc().objects()[0].shape, Some(Shape::Extrude(_))));
}
