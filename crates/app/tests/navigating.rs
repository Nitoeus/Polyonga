//! Moving through the scene with the keyboard, and the menu of the right mouse button.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Popup, Pos2, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::mesh_edit::Element;
use polyonga_core::geometry::Shape;
use polyonga_core::{Lang, Object};

fn right_button(ui: &Ui, pos: Pos2, pressed: bool) {
    let (button, modifiers) = (PointerButton::Secondary, Modifiers::NONE);
    ui.event(Event::PointerButton { pos, button, pressed, modifiers });
}

fn right_click(ui: &mut Ui, pos: Pos2) {
    ui.hover_at(pos);
    ui.run();
    right_button(ui, pos, true);
    right_button(ui, pos, false);
    ui.run();
}

fn is_menu_open(ui: &Ui) -> bool {
    Popup::is_any_open(&ui.ctx)
}

fn has(ui: &Ui, label: &str) -> bool {
    ui.query_all_by_role_and_label(Role::Button, label).next().is_some()
}

fn add(ui: &mut Ui, x: f32) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut object = Object::new("thing", Some(Shape::Box(Default::default())));
    object.transform.position.x = x;
    session.edit(|doc| doc.add(object)).unwrap();
    session.selection.clear();
    drop(session);
    ui.run();
}

fn hold(ui: &mut Ui, key: Key, frames: usize) {
    ui.key_down(key);
    for _ in 0..frames {
        ui.step();
    }
    ui.key_up(key);
    ui.run();
}

#[test]
fn flies_with_the_right_button() {
    let mut ui = open();
    add(&mut ui, 0.0);
    let pos = in_view(&ui, 0.5, 0.5);
    let start = ui.state().editor.camera;
    let tool = ui.state().editor.tool;
    ui.hover_at(pos);
    ui.run();
    right_button(&ui, pos, true);
    ui.step();
    hold(&mut ui, Key::W, 6);
    let ahead = ui.state().editor.camera;
    assert!((ahead.target - start.target).dot(-start.backward()) > 0.1, "W goes where the camera looks");
    hold(&mut ui, Key::E, 6);
    let above = ui.state().editor.camera;
    assert!(above.target.y > ahead.target.y + 0.1, "E goes up");
    hold(&mut ui, Key::D, 6);
    assert!((ui.state().editor.camera.target - above.target).dot(start.right()) > 0.1, "D goes to the right");
    assert_eq!(ui.state().editor.tool, tool, "the letters choose no tools meanwhile");
    right_button(&ui, pos, false);
    ui.run();
    assert!(!is_menu_open(&ui), "letting go after flying is no click");
    let end = ui.state().editor.camera;
    ui.key_press(Key::E);
    ui.run();
    assert_eq!(ui.state().editor.tool, Tool::Rotate, "without the button they do again");
    assert_eq!(ui.state().editor.camera, end);
}

#[test]
fn arrows_move_the_view_or_the_selection() {
    let mut ui = open();
    add(&mut ui, 0.0);
    let start = ui.state().editor.camera;
    hold(&mut ui, Key::ArrowUp, 6);
    let moved = ui.state().editor.camera.target - start.target;
    assert!(moved.length() > 0.1 && moved.y.abs() < 1e-5, "level: {moved}");

    act(&mut ui, Action::SelectAll);
    let camera = ui.state().editor.camera;
    ui.key_press(Key::PageUp);
    ui.run();
    assert_eq!(ui.state().editor.camera, camera);
    let position = ui.state().shared.lock().doc().objects()[0].transform.position;
    assert_eq!(position, Vec3::new(0.0, 0.25, 0.0));
}

#[test]
fn menu_fits_to_what_is_clicked() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::En, true);
    add(&mut ui, -1.2);
    add(&mut ui, 1.2);
    let [left, right] = [-1.2, 1.2].map(|x| at(&ui, Vec3::new(x, 0.5, 0.0)));
    right_click(&mut ui, left);
    assert!(is_menu_open(&ui));
    assert_eq!(ui.state().shared.lock().selection.len(), 1, "selects what is below the pointer");
    shot(&mut ui, "menu_object");
    assert!(has(&ui, "Drop to ground"));
    ui.key_press(Key::Escape);
    ui.run();
    assert!(!is_menu_open(&ui));
    assert_eq!(ui.state().shared.lock().selection.len(), 1, "Escape only closes the menu");

    // The menu works on everything that was selected.
    act(&mut ui, Action::SelectAll);
    right_click(&mut ui, right);
    assert_eq!(ui.state().shared.lock().selection.len(), 2);
    shot(&mut ui, "menu_objects");
    ui.key_press(Key::Escape);
    ui.run();

    let empty = in_view(&ui, 0.06, 0.2);
    right_click(&mut ui, empty);
    assert!(ui.state().shared.lock().selection.is_empty());
    shot(&mut ui, "menu_empty");
    click(&mut ui, "Controls");
    assert!(ui.state().editor.dialog.is_some() && !is_menu_open(&ui));
}

#[test]
fn dragging_still_orbits() {
    let mut ui = open();
    add(&mut ui, 0.0);
    let (from, yaw) = (in_view(&ui, 0.5, 0.5), ui.state().editor.camera.yaw);
    ui.hover_at(from);
    ui.run();
    right_button(&ui, from, true);
    ui.step();
    for i in 1..=5 {
        ui.hover_at(from + vec2(12.0 * i as f32, 0.0));
        ui.step();
    }
    right_button(&ui, from + vec2(60.0, 0.0), false);
    ui.run();
    assert!((ui.state().editor.camera.yaw - yaw).abs() > 0.2);
    assert!(!is_menu_open(&ui));
}

#[test]
fn menu_shows_the_tools_of_a_face() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    let front = at(&ui, Vec3::new(0.0, 0.5, 0.5));
    right_click(&mut ui, front);
    assert_eq!(ui.state().editor.mesh_edit.as_ref().unwrap().faces.len(), 1);
    shot(&mut ui, "menu_face");
    // The same names are in the panel, so the menu's own entry is the last one.
    let entry = ui.query_all_by_role_and_label(Role::Button, "\u{c7}\u{131}kart").last().unwrap().rect().center();
    click_at(&mut ui, entry);
    assert_eq!(mesh(&ui).faces.len(), 10);
    assert!(!is_menu_open(&ui));
}
