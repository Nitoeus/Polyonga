//! Numbers that are typed while something is dragged.

mod common;

use common::*;
use eframe::egui::{Event, Key, Pos2, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::mesh_edit::Element;
use polyonga_core::geometry::{MeshOp, Shape};
use polyonga_core::{Lang, Object, Transform};

/// One box in the middle, which is selected.
fn one_box() -> Ui {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let id = session.edit(|doc| doc.add(Object::new("box", Some(Shape::Box(Default::default()))))).unwrap();
    session.selection = vec![id];
    ui.state_mut().editor.frame(&session);
    ui.state_mut().editor.camera.distance *= 2.0;
    drop(session);
    ui.run();
    ui
}

fn place(ui: &Ui) -> Transform {
    ui.state().shared.lock().doc().objects()[0].transform
}

/// Like a keyboard: a key and the text that it makes.
fn press(ui: &mut Ui, text: &str) {
    for c in text.chars() {
        let key = match c {
            ',' => Key::Comma,
            '.' => Key::Period,
            '-' => Key::Minus,
            c => Key::from_name(&c.to_string()).unwrap(),
        };
        ui.key_down(key);
        ui.event(Event::Text(c.into()));
        ui.key_up(key);
        ui.step();
    }
}

/// Presses the mouse button at a place and moves it a little.
fn hold(ui: &mut Ui, from: Pos2, to: Pos2) {
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    for i in 1..=4 {
        ui.hover_at(from + (to - from) * (i as f32 / 4.0));
        ui.step();
    }
}

fn tip(ui: &Ui, axis: Vec3) -> Pos2 {
    let origin = at(ui, place(ui).position);
    origin + (at(ui, place(ui).position + axis) - origin).normalized() * 80.0
}

#[test]
fn a_typed_number_moves_exactly_as_far() {
    let mut ui = one_box();
    let camera = ui.state().editor.camera;
    let (from, to) = (tip(&ui, Vec3::X), tip(&ui, Vec3::X) + vec2(30.0, 0.0));
    hold(&mut ui, from, to);
    assert!(place(&ui).position.x > 0.0);
    ui.get_by_label_contains("Tam miktar i\u{e7}in say\u{131} yaz");
    press(&mut ui, "1,25");
    assert!((place(&ui).position - Vec3::X * 1.25).length() < 1e-4, "{:?}", place(&ui));
    shot(&mut ui, "typed_move");
    // The pointer no longer counts, not even after Enter with the button still down.
    ui.hover_at(to + vec2(90.0, 20.0));
    ui.step();
    ui.key_press(Key::Enter);
    ui.step();
    ui.hover_at(to + vec2(150.0, 40.0));
    ui.step();
    ui.drop_at(to + vec2(150.0, 40.0));
    ui.run();
    assert!((place(&ui).position - Vec3::X * 1.25).length() < 1e-4, "{:?}", place(&ui));
    assert_eq!(ui.state().shared.lock().selection.len(), 1);
    assert_eq!(ui.state().editor.camera, camera, "1 and 5 change the view at other times");
    act(&mut ui, Action::Undo);
    assert_eq!(place(&ui).position, Vec3::ZERO, "one step");
}

#[test]
fn numbers_follow_the_direction_and_letting_go_keeps_them() {
    let mut ui = one_box();
    let (from, to) = (tip(&ui, Vec3::X), tip(&ui, Vec3::X) - vec2(40.0, 0.0));
    hold(&mut ui, from, to);
    press(&mut ui, "2");
    assert!((place(&ui).position + Vec3::X * 2.0).length() < 1e-4, "{:?}", place(&ui));
    press(&mut ui, "-");
    assert!((place(&ui).position - Vec3::X * 2.0).length() < 1e-4, "{:?}", place(&ui));
    ui.key_press(Key::Backspace);
    ui.step();
    press(&mut ui, "3");
    ui.drop_at(to);
    ui.run();
    assert!((place(&ui).position - Vec3::X * 3.0).length() < 1e-4, "{:?}", place(&ui));
    assert_eq!(object_count(&ui), 1, "Backspace deletes a digit and not the box");
}

#[test]
fn escape_puts_things_back() {
    let mut ui = one_box();
    let (from, to) = (tip(&ui, Vec3::X), tip(&ui, Vec3::X) + vec2(40.0, 0.0));
    hold(&mut ui, from, to);
    press(&mut ui, "7");
    ui.key_press(Key::Escape);
    ui.step();
    assert_eq!(place(&ui).position, Vec3::ZERO);
    ui.hover_at(to + vec2(50.0, 0.0));
    ui.step();
    ui.drop_at(to + vec2(50.0, 0.0));
    ui.run();
    assert_eq!(place(&ui).position, Vec3::ZERO);
    assert_eq!(ui.state().shared.lock().selection.len(), 1, "Escape does not reach the selection");
    // Afterwards the keys mean what they always do.
    let yaw = ui.state().editor.camera.yaw;
    press(&mut ui, "3");
    ui.run();
    assert_ne!(ui.state().editor.camera.yaw, yaw);
}

#[test]
fn angles_and_sizes_are_typed_too() {
    let mut ui = one_box();
    act(&mut ui, Action::SetTool(Tool::Scale));
    let from = tip(&ui, Vec3::X);
    hold(&mut ui, from, from + vec2(20.0, 0.0));
    press(&mut ui, "0,5");
    shot(&mut ui, "typed_size");
    ui.drop_at(from + vec2(20.0, 0.0));
    ui.run();
    assert!((place(&ui).scale - Vec3::new(0.5, 1.0, 1.0)).length() < 1e-4, "{:?}", place(&ui));

    act(&mut ui, Action::Undo);
    act(&mut ui, Action::SetTool(Tool::Rotate));
    // The ring around the vertical axis, on the side of the camera.
    let toward = ui.state().editor.camera.backward().with_y(0.0).normalize();
    let side = Vec3::Y.cross(toward) * 0.1;
    let center = Vec3::Y * 0.5;
    let per_point = 0.1 / at(&ui, center + side).distance(at(&ui, center));
    let from = at(&ui, center + toward * 82.8 * per_point);
    hold(&mut ui, from, from + vec2(40.0, 0.0));
    assert!(place(&ui).rotation.y.abs() > 1.0, "{:?}", place(&ui));
    press(&mut ui, "45");
    shot(&mut ui, "typed_turn");
    ui.drop_at(from + vec2(40.0, 0.0));
    ui.run();
    assert!((place(&ui).rotation.y.abs() - 45.0).abs() < 1e-2, "{:?}", place(&ui));
}

#[test]
fn the_arrow_of_an_operation_takes_numbers() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    let shape = mesh(&ui);
    let top = (0..shape.faces.len()).filter(|&f| shape.face_normal(f).y > 0.9).collect();
    ui.state_mut().editor.camera.distance *= 2.0;
    act(&mut ui, Action::Mesh(MeshOp::ExtrudeFaces { faces: top, distance: 0.25 }));
    let end = at(&ui, Vec3::new(0.0, 1.25, 0.0));
    hold(&mut ui, end - vec2(0.0, 40.0), end - vec2(0.0, 60.0));
    press(&mut ui, "0.8");
    ui.key_press(Key::Enter);
    ui.step();
    ui.drop_at(end - vec2(0.0, 60.0));
    ui.run();
    let height = mesh(&ui).positions.iter().map(|p| p.y).fold(0.0, f32::max);
    assert!((height - 1.8).abs() < 1e-3, "{height}");
    assert!(ui.state().editor.mesh_edit.is_some());
}

#[test]
fn a_number_needs_no_movement_first() {
    let mut ui = one_box();
    let from = tip(&ui, Vec3::X);
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    ui.step();
    press(&mut ui, "1");
    // Far enough that this becomes a drag for the system as well.
    for i in 1..5 {
        ui.hover_at(from + vec2(12.0, 4.0) * i as f32);
        ui.step();
    }
    press(&mut ui, ",25");
    assert!((place(&ui).position - Vec3::X * 1.25).length() < 1e-4, "{:?}", place(&ui));
    ui.key_press(Key::Enter);
    ui.step();
    ui.hover_at(from + vec2(150.0, 0.0));
    ui.step();
    ui.drop_at(from + vec2(150.0, 0.0));
    ui.run();
    assert!((place(&ui).position - Vec3::X * 1.25).length() < 1e-4, "{:?}", place(&ui));
    act(&mut ui, Action::Undo);
    assert_eq!(place(&ui).position, Vec3::ZERO);
}

#[test]
fn short_ways_have_a_direction_too() {
    let mut ui = one_box();
    let from = tip(&ui, Vec3::X);
    let to = from - vec2(9.0, 0.0);
    hold(&mut ui, from, to);
    assert_eq!(place(&ui).position, Vec3::ZERO, "less than half a step of the grid");
    press(&mut ui, "2");
    ui.drop_at(to);
    ui.run();
    assert!((place(&ui).position + Vec3::X * 2.0).length() < 1e-4, "{:?}", place(&ui));
}

#[test]
fn numbers_do_not_go_into_a_field() {
    let mut ui = one_box();
    ui.get_by_role_and_label(Role::TextInput, "Par\u{e7}a veya \u{15f}ekil ara").click();
    ui.run();
    assert!(ui.ctx.egui_wants_keyboard_input());
    let from = tip(&ui, Vec3::X);
    hold(&mut ui, from, from + vec2(30.0, 0.0));
    press(&mut ui, "3");
    ui.drop_at(from + vec2(30.0, 0.0));
    ui.run();
    assert!((place(&ui).position - Vec3::X * 3.0).length() < 1e-4, "{:?}", place(&ui));
}

#[test]
fn letting_go_while_moving_is_still_one_step() {
    let mut ui = one_box();
    ui.state_mut().editor.settings.snap = false;
    let from = tip(&ui, Vec3::X);
    hold(&mut ui, from, from + vec2(40.0, 0.0));
    let before = place(&ui).position;
    // The last movement and the release come together.
    ui.hover_at(from + vec2(60.0, 0.0));
    ui.drop_at(from + vec2(60.0, 0.0));
    ui.step();
    ui.run();
    assert!(place(&ui).position.x > before.x);
    act(&mut ui, Action::Undo);
    assert_eq!(place(&ui).position, Vec3::ZERO);
}

#[test]
fn other_changes_end_a_drag_of_points() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Edge);
    let shared = ui.state().shared.clone();
    let id = shared.lock().doc().objects()[0].id;
    let mut open_box = mesh(&ui);
    let top = (0..6).find(|&f| open_box.face_normal(f).y > 0.9).unwrap();
    open_box.faces.remove(top);
    let count = open_box.positions.len();
    let set = |mesh: polyonga_core::geometry::Mesh| {
        let shape = Shape::Mesh(mesh.into());
        shared.lock().edit(|doc| doc.get_mut(id).map(|o| o.shape = Some(shape))).unwrap();
    };
    set(open_box.clone());
    ui.run();
    ui.state_mut().editor.camera.distance *= 2.0;
    ui.run();
    let middle = Vec3::new(0.0, 1.0, 0.5);
    let pos = at(&ui, middle);
    click_at(&mut ui, pos);
    assert_eq!(ui.state().editor.mesh_edit.as_ref().unwrap().edges.len(), 1);
    let from = at(&ui, middle) + (at(&ui, middle + Vec3::Y) - at(&ui, middle)).normalized() * 80.0;
    hold(&mut ui, from, from - vec2(0.0, 25.0));
    assert_ne!(mesh(&ui), open_box, "the edge follows");
    // Extrudes at other times, which must not happen to something that is held.
    press(&mut ui, "X");
    ui.hover_at(from - vec2(0.0, 30.0));
    ui.step();
    assert_eq!(mesh(&ui).positions.len(), count);
    // An AI can change the model at any time. That stays.
    let mut other = open_box.clone();
    other.positions[0].x -= 1.0;
    set(other.clone());
    for i in 0..3 {
        ui.hover_at(from - vec2(0.0, 40.0 + i as f32 * 5.0));
        ui.step();
    }
    ui.drop_at(from - vec2(0.0, 50.0));
    ui.run();
    assert_eq!(mesh(&ui), other);
}

#[test]
fn escape_leaves_a_name_that_the_same_press_ended() {
    let mut ui = one_box();
    ui.state_mut().editor.left_tab = polyonga::editor::LeftTab::Scene;
    ui.run();
    let row = ui.get_all_by_label("box").map(|n| n.rect()).find(|r| r.left() < 300.0).expect("its line in the list");
    double_click_at(&mut ui, row.center());
    ui.event(Event::Text("crate".into()));
    ui.run();
    let from = tip(&ui, Vec3::X);
    hold(&mut ui, from, from + vec2(60.0, 0.0));
    assert!(place(&ui).position.x > 0.0);
    let name = |ui: &Ui| ui.state().shared.lock().doc().objects()[0].name.clone();
    let typed = name(&ui);
    assert!(typed.contains("crate"), "{typed}");
    ui.key_press(Key::Escape);
    ui.step();
    ui.drop_at(from + vec2(60.0, 0.0));
    ui.run();
    assert_eq!((place(&ui).position, name(&ui)), (Vec3::ZERO, typed));
}
