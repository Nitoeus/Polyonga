//! Repeating a copy, and copying the look of a shape.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Mat4, Quat, Vec3, vec3};
use polyonga::actions::{Action, LinkAction, LookAction};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::{Lang, Object, ObjectId, Transform};

fn add(ui: &mut Ui, size: Vec3, at: Vec3, color: u16) -> ObjectId {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut object = Object::new("step", Some(Shape::Box(BoxShape { size })));
    object.transform = Transform::at(at);
    object.colors = vec![color];
    let id = session.edit(|doc| doc.add(object)).unwrap();
    session.selection = vec![id];
    drop(session);
    ui.run();
    id
}

fn places(ui: &Ui) -> Vec<Vec3> {
    let session = ui.state().shared.lock();
    session.doc().objects().iter().map(|o| session.doc().world_matrix(o.id).w_axis.truncate()).collect()
}

fn move_selection(ui: &mut Ui, change: Mat4) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let id = session.selection[0];
    session.edit(|doc| doc.set_world_matrix(id, change * doc.world_matrix(id))).unwrap();
    drop(session);
    ui.run();
}

fn repeat(ui: &mut Ui) {
    ui.key_press_modifiers(Modifiers::COMMAND, Key::R);
    ui.run();
}

#[test]
fn stairs_grow_with_every_key_press() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    add(&mut ui, vec3(2.0, 0.25, 0.5), Vec3::ZERO, 5);
    act(&mut ui, Action::Duplicate);
    repeat(&mut ui);
    assert_eq!(object_count(&ui), 2, "a copy that was not moved is not repeated");
    move_selection(&mut ui, Mat4::from_translation(vec3(0.0, 0.25, -0.5)));
    ui.get_by_label_contains("Ctrl + R");
    for _ in 0..6 {
        repeat(&mut ui);
    }
    let places = places(&ui);
    assert_eq!(places.len(), 8);
    for (i, place) in places.iter().enumerate() {
        assert!(place.distance(vec3(0.0, 0.25, -0.5) * i as f32) < 1e-4, "{i}: {place}");
    }
    let shared = ui.state().shared.clone();
    {
        let mut session = shared.lock();
        session.selection = session.doc().objects().iter().map(|o| o.id).collect();
        ui.state_mut().editor.frame(&session);
    }
    shot(&mut ui, "repeat_stairs");

    // After undoing, it goes on from the copy that is left.
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Undo);
    assert_eq!(object_count(&ui), 6);
    add(&mut ui, Vec3::ONE, vec3(9.0, 0.0, 0.0), 1);
    repeat(&mut ui);
    let last = *self::places(&ui).last().unwrap();
    assert!(last.distance(vec3(0.0, 1.5, -3.0)) < 1e-4, "{last}");
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Redo);
    let count = object_count(&ui);
    repeat(&mut ui);
    assert_eq!(object_count(&ui), count, "no copy lands on one that came back");
}

#[test]
fn turns_are_repeated_and_links_stay() {
    let mut ui = open();
    let first = add(&mut ui, Vec3::ONE, vec3(3.0, 0.0, 0.0), 1);
    act(&mut ui, Action::Link(LinkAction::Duplicate));
    move_selection(&mut ui, Mat4::from_quat(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)));
    for _ in 0..6 {
        repeat(&mut ui);
    }
    let places = places(&ui);
    assert_eq!(places.len(), 8);
    assert!(places.iter().all(|p| (p.length() - 3.0).abs() < 1e-3), "a full circle: {places:?}");
    assert!(places.iter().sum::<Vec3>().length() < 1e-2, "{places:?}");
    assert_eq!(ui.state().shared.lock().doc().linked_with(first).len(), 8);
}

#[test]
fn a_look_goes_from_one_shape_to_others() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let source = add(&mut ui, Vec3::ONE, Vec3::ZERO, 6);
    let shared = ui.state().shared.clone();
    shared.lock().edit(|doc| doc.get_mut(source).map(|o| o.smooth = 33.0)).unwrap();
    let others = [add(&mut ui, Vec3::ONE, vec3(2.0, 0.0, 0.0), 1), add(&mut ui, Vec3::ONE, vec3(4.0, 0.0, 0.0), 2)];
    assert!(
        ui.query_by_role_and_label(Role::Button, "G\u{f6}r\u{fc}n\u{fc}m\u{fc} yap\u{131}\u{15f}t\u{131}r").is_none()
    );
    shared.lock().selection = vec![source];
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::C);
    ui.run();
    assert!(ui.state().editor.look.is_some());
    assert!(ui.state().editor.copied.is_none(), "the clipboard is something else");
    ui.get_by_role_and_label(Role::Button, "G\u{f6}r\u{fc}n\u{fc}m\u{fc} ver").scroll_to_me();
    ui.run();
    shot(&mut ui, "look_buttons");
    shared.lock().selection = others.to_vec();
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::V);
    ui.run();
    let session = shared.lock();
    for id in others {
        let object = session.doc().get(id).unwrap();
        assert_eq!((object.swatch(0), object.smooth), (6, 33.0));
    }
    assert_eq!(object_count_of(&session), 3);
}

fn object_count_of(session: &polyonga_core::Session) -> usize {
    session.doc().objects().len()
}

#[test]
fn moving_everything_does_not_change_the_step() {
    let mut ui = open();
    let first = add(&mut ui, Vec3::ONE, Vec3::ZERO, 1);
    act(&mut ui, Action::Duplicate);
    move_selection(&mut ui, Mat4::from_translation(Vec3::X * 2.0));
    let shared = ui.state().shared.clone();
    let copy = shared.lock().selection[0];
    let both = |by: Vec3| {
        let mut session = shared.lock();
        let change = Mat4::from_translation(by);
        session
            .edit(|doc| {
                [first, copy].iter().try_for_each(|&id| doc.set_world_matrix(id, change * doc.world_matrix(id)))
            })
            .unwrap();
    };
    both(Vec3::Z * 5.0);
    ui.run();
    repeat(&mut ui);
    assert!(places(&ui)[2].distance(vec3(4.0, 0.0, 5.0)) < 1e-4, "{:?}", places(&ui));
    // Moving only the first one away does not change it either.
    shared.lock().edit(|doc| doc.set_transform(first, Transform::at(Vec3::Y * 9.0))).unwrap();
    ui.run();
    repeat(&mut ui);
    assert!(places(&ui)[3].distance(vec3(6.0, 0.0, 5.0)) < 1e-4, "{:?}", places(&ui));
}

#[test]
fn undoing_and_redoing_a_move_can_still_be_repeated() {
    let mut ui = open();
    add(&mut ui, Vec3::ONE, Vec3::ZERO, 1);
    act(&mut ui, Action::Duplicate);
    move_selection(&mut ui, Mat4::from_translation(Vec3::X * 2.0));
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Redo);
    act(&mut ui, Action::Redo);
    repeat(&mut ui);
    assert!(places(&ui)[2].distance(Vec3::X * 4.0) < 1e-4, "{:?}", places(&ui));
}

#[test]
fn older_copies_are_not_repeated_by_surprise() {
    let mut ui = open();
    add(&mut ui, Vec3::ONE, Vec3::ZERO, 1);
    act(&mut ui, Action::Duplicate);
    move_selection(&mut ui, Mat4::from_translation(Vec3::X * 2.0));
    add(&mut ui, Vec3::ONE, Vec3::Z * 5.0, 1);
    act(&mut ui, Action::Group);
    act(&mut ui, Action::Duplicate);
    move_selection(&mut ui, Mat4::from_translation(Vec3::X * 3.0));
    act(&mut ui, Action::Ungroup);
    let count = object_count(&ui);
    repeat(&mut ui);
    assert_eq!(object_count(&ui), count);
}

#[test]
fn a_copy_below_another_one_goes_along() {
    let mut ui = open();
    let block = add(&mut ui, Vec3::ONE, vec3(0.0, 1.0, 0.0), 1);
    let wall = add(&mut ui, vec3(4.0, 3.0, 0.2), Vec3::ZERO, 2);
    let shared = ui.state().shared.clone();
    shared.lock().selection = vec![block, wall];
    act(&mut ui, Action::Duplicate);
    let [block, wall] = shared.lock().selection[..] else { panic!("two copies") };
    let step = Mat4::from_translation(Vec3::Z * 3.0);
    let mut session = shared.lock();
    session
        .edit(|doc| [block, wall].iter().try_for_each(|&id| doc.set_world_matrix(id, step * doc.world_matrix(id))))
        .unwrap();
    session.edit(|doc| doc.boolean(wall, block, polyonga_core::geometry::BooleanOp::Subtract)).unwrap();
    drop(session);
    ui.run();
    repeat(&mut ui);
    let session = shared.lock();
    let new = session.selection[0];
    assert_eq!(session.selection.len(), 1);
    assert!(session.doc().world_matrix(new).w_axis.truncate().distance(Vec3::Z * 6.0) < 1e-4);
}

#[test]
fn groups_are_not_offered_a_look() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shape = add(&mut ui, Vec3::ONE, Vec3::ZERO, 1);
    act(&mut ui, Action::CopyLook(LookAction::Copy));
    let mut groups = Vec::new();
    let shared = ui.state().shared.clone();
    for i in 1..3 {
        add(&mut ui, Vec3::ONE, Vec3::X * 2.0 * i as f32, 1);
        act(&mut ui, Action::Group);
        groups.push(shared.lock().selection[0]);
    }
    let offered = |ui: &Ui| ui.query_all_by_label("G\u{f6}r\u{fc}n\u{fc}m\u{fc} yap\u{131}\u{15f}t\u{131}r").count();
    shared.lock().selection = groups.clone();
    ui.run();
    assert_eq!(offered(&ui), 0);
    shared.lock().selection = vec![groups[0], shape];
    ui.run();
    assert_eq!(offered(&ui), 1);
}

#[test]
fn a_copy_that_comes_back_is_not_covered_by_another() {
    let mut ui = open();
    add(&mut ui, Vec3::ONE, Vec3::ZERO, 1);
    act(&mut ui, Action::Duplicate);
    move_selection(&mut ui, Mat4::from_translation(Vec3::X * 2.0));
    repeat(&mut ui);
    act(&mut ui, Action::Delete);
    act(&mut ui, Action::Undo);
    assert_eq!(object_count(&ui), 3);
    repeat(&mut ui);
    assert_eq!(object_count(&ui), 3);
}
