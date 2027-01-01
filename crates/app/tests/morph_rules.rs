//! Shape keys in the window together with names, links, undo and amounts that change.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, Role, ViewportEvent, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::{Action, AnimAction, LinkAction};
use polyonga::dialogs::{Dialog, Next};
use polyonga::mesh_edit::Element;
use polyonga::morphing::{MorphAction, edited};
use polyonga::workspace::Workspace;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{MeshOp, Shape};
use polyonga_core::{Document, Evaluator, Lang, ObjectId};

/// A box with a key that lifts its upper points by one meter.
fn open_tall() -> (Ui, ObjectId) {
    let mut ui = start(vec2(1360.0, 840.0), Lang::En, true);
    edit(&mut ui, Shape::Box(BoxShape { size: Vec3::splat(2.0) }), vec![], Element::Face);
    let id = with(&ui, |doc| doc.objects()[0].id);
    let positions = mesh(&ui).positions;
    let moves = positions.iter().map(|p| if p.y > 1.0 { Vec3::Y } else { Vec3::ZERO }).collect();
    ui.state().shared.lock().edit(|doc| doc.insert_morph(id, "tall", moves)).unwrap();
    ui.run();
    (ui, id)
}

fn with<T>(ui: &Ui, f: impl FnOnce(&Document) -> T) -> T {
    f(ui.state().shared.lock().doc())
}

fn names(ui: &Ui, id: ObjectId) -> Vec<String> {
    with(ui, |doc| doc.get(id).unwrap().morphs().iter().map(|k| k.name.clone()).collect())
}

fn type_name(ui: &mut Ui, text: &str) {
    ui.get_by_label("Name of the shape key").scroll_to_me();
    ui.run();
    ui.get_by_label("Name of the shape key").click();
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    for letter in text.chars() {
        ui.get_by_label("Name of the shape key").type_text(&letter.to_string());
        ui.run();
    }
}

#[test]
fn names_are_taken_over_when_they_are_complete() {
    let (mut ui, id) = open_tall();
    act(&mut ui, Action::ToggleMeshEdit);
    // The skeleton sits on the shape itself.
    act(&mut ui, Action::Enter(Workspace::Animate));
    act(&mut ui, Action::Animate(AnimAction::Shapes));
    let shared = ui.state().shared.clone();
    ui.state_mut().editor.animating.seek(10.0);
    ui.state_mut().editor.change_pose(&mut shared.lock(), false, |rig| rig.set_shape("tall", 1.0)).unwrap();
    act(&mut ui, Action::Enter(Workspace::Model));

    let before = shared.lock().revision();
    type_name(&mut ui, "open mouth 2");
    assert_eq!(shared.lock().revision(), before, "nothing happens while typing");
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!(names(&ui, id), ["open mouth 2"]);
    let track = |ui: &Ui| {
        with(ui, |doc| {
            let rig = doc.rig_of(id).unwrap().1.clone();
            rig.clips()[0].tracks().iter().map(|t| rig.name_of(t.bone).unwrap().to_owned()).collect::<Vec<_>>()
        })
    };
    assert_eq!(track(&ui), ["open mouth 2"]);

    // Escape keeps the old name, and so does an empty field. A click elsewhere is enough.
    type_name(&mut ui, "wrong");
    ui.key_press(Key::Escape);
    ui.run();
    assert_eq!(names(&ui, id), ["open mouth 2"]);
    type_name(&mut ui, " ");
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!(names(&ui, id), ["open mouth 2"]);
    type_name(&mut ui, "smile");
    let sky = in_view(&ui, 0.02, 0.02);
    click_at(&mut ui, sky);
    ui.run();
    assert_eq!((names(&ui, id), track(&ui)), (vec!["smile".to_owned()], vec!["smile".to_owned()]));
}

#[test]
fn looking_at_large_values_changes_nothing() {
    for width in [1360.0, 900.0] {
        let (mut ui, id) = open_tall();
        act(&mut ui, Action::ToggleMeshEdit);
        ui.set_size(vec2(width, 840.0));
        ui.state().shared.lock().edit(|doc| doc.set_morph(id, "tall", 1.25)).unwrap();
        let revision = ui.state().shared.lock().revision();
        ui.run();
        ui.run();
        assert_eq!(ui.state().shared.lock().revision(), revision, "{width}");
        assert!(ui.state().shared.lock().selection == [id]);
    }
}

#[test]
fn linked_copies_do_not_keep_the_tool_open() {
    let (mut ui, id) = open_tall();
    act(&mut ui, Action::Morph(MorphAction::Edit(0)));
    ui.run();
    assert!(edited(&ui.state().shared.lock()).is_some());
    act(&mut ui, Action::Link(LinkAction::Duplicate));
    ui.run();
    assert!(edited(&ui.state().shared.lock()).is_none());
    assert!(ui.state().editor.mesh_edit.is_none());
    assert!(with(&ui, |doc| doc.objects().iter().filter(|o| o.morphs().len() == 1).count() == 2));
    assert_eq!(with(&ui, |doc| Evaluator::default().bounds(doc, &[id]).max.y), 2.0);
}

#[test]
fn leaving_a_form_keeps_what_was_undone() {
    let (mut ui, id) = open_tall();
    act(&mut ui, Action::Morph(MorphAction::Edit(0)));
    ui.run();
    let verts: Vec<u32> = (0..8).filter(|&v| mesh(&ui).positions[v as usize].y > 1.0).collect();
    act(&mut ui, Action::Mesh(MeshOp::MoveVerts { verts, offset: Vec3::Y, radius: 0.0 }));
    act(&mut ui, Action::Morph(MorphAction::Finish));
    ui.state().shared.lock().edit(|doc| doc.set_morph(id, "tall", 1.0)).unwrap();
    ui.run();
    let made = with(&ui, Document::clone);
    for _ in 0..2 {
        act(&mut ui, Action::Undo);
        ui.run();
    }
    assert!(edited(&ui.state().shared.lock()).is_some());
    act(&mut ui, Action::Morph(MorphAction::Finish));
    assert!(edited(&ui.state().shared.lock()).is_none());
    for _ in 0..2 {
        act(&mut ui, Action::Redo);
        ui.run();
    }
    assert_eq!(with(&ui, Document::clone), made);
}

#[test]
fn a_changed_amount_keeps_forms_and_rest_apart() {
    for is_edited in [false, true] {
        let (mut ui, id) = open_tall();
        if is_edited {
            act(&mut ui, Action::Morph(MorphAction::Edit(0)));
            ui.run();
        }
        // A cut around the box, first in the middle and then higher.
        let now = mesh(&ui);
        let point = |y: f32| now.positions.iter().position(|p| (p.x, p.y, p.z) == (1.0, y, 1.0)).unwrap() as u32;
        let (low, high) = (point(0.0), point(if is_edited { 3.0 } else { 2.0 }));
        act(&mut ui, Action::Mesh(MeshOp::LoopCut { edge: (low.min(high), low.max(high)), position: 0.5 }));
        let shared = ui.state().shared.clone();
        let mut tool = ui.state_mut().editor.mesh_edit.take().unwrap();
        let (_, amount, _) = tool.adjust.as_mut().unwrap().value().unwrap();
        *amount = 0.75;
        tool.readjust(&mut shared.lock()).unwrap();
        ui.state_mut().editor.mesh_edit = Some(tool);
        act(&mut ui, Action::Morph(MorphAction::Finish));
        let heights = |offset: Vec3| mesh(&ui).positions.iter().map(|p| (*p + offset).y).collect::<Vec<_>>();
        let moves = with(&ui, |doc| doc.get(id).unwrap().morphs()[0].moves.clone());
        assert_eq!(moves.len(), 12);
        for (y, m) in heights(vec3(0.0, 0.0, 0.0)).into_iter().zip(moves.iter()) {
            // Every point keeps its place on the straight edge in both forms.
            assert!((m.y - y * 0.5).abs() < 1e-5, "{is_edited}: {y} moves by {m}");
        }
        assert!(heights(Vec3::ZERO).iter().any(|y| (y - 1.5).abs() < 1e-5 || (y - 0.5).abs() < 1e-5));
    }
}

#[test]
fn new_keys_of_one_model_have_names_of_their_own() {
    let (mut ui, first) = open_tall();
    act(&mut ui, Action::ToggleMeshEdit);
    let shared = ui.state().shared.clone();
    let second = {
        let mut session = shared.lock();
        let second = session.edit(|doc| doc.duplicate(&[first])).unwrap()[0];
        session.edit(|doc| doc.group(&[first, second], "model", Vec3::ZERO)).unwrap();
        second
    };
    for id in [first, second] {
        shared.lock().selection = vec![id];
        ui.run();
        act(&mut ui, Action::Morph(MorphAction::Add));
        ui.run();
        act(&mut ui, Action::Morph(MorphAction::Finish));
    }
    assert_eq!(
        (names(&ui, first), names(&ui, second)),
        (vec!["tall".into(), "Form 1".into()], vec!["tall".into(), "Form 2".into()])
    );
}

#[test]
fn saving_and_closing_take_the_name_that_is_typed() {
    let (mut ui, id) = open_tall();
    act(&mut ui, Action::ToggleMeshEdit);
    let shared = ui.state().shared.clone();
    let path = data_dir().join("typed.polyonga");
    polyonga::files::save(&mut ui.state_mut().editor, &shared, &path, None).unwrap();
    type_name(&mut ui, "smile");
    ui.key_press_modifiers(Modifiers::COMMAND, Key::S);
    ui.run();
    assert_eq!(names(&ui, id), ["smile"]);
    assert!(!shared.lock().is_dirty());
    assert!(std::fs::read_to_string(&path).unwrap().contains("\"smile\""));
    // The field still has the keyboard.
    ui.get_by_label("Name of the shape key").type_text("s");
    ui.run();
    assert_eq!(names(&ui, id), ["smile"]);

    let close = |ui: &mut Ui| {
        let window = ui.input().viewport_id;
        ui.input_mut().viewports.entry(window).or_default().events.push(ViewportEvent::Close);
        ui.step();
        ui.input_mut().viewports.entry(window).or_default().events.clear();
        // The program would end now, so it never comes to rest.
        ui.run_steps(3);
    };
    close(&mut ui);
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Unsaved(Next::Quit))));
    assert!(ui.state().editor.exit.is_none());
    assert_eq!(names(&ui, id).len(), 1);
    assert_ne!(names(&ui, id), ["smile"]);

    // Without a new name, the program ends at once.
    ui.state_mut().editor.dialog = None;
    shared.lock().mark_saved();
    ui.run();
    close(&mut ui);
    assert_eq!(ui.state().editor.exit, Some(false));
}

#[test]
fn a_press_that_ends_typing_does_its_own_work() {
    let (mut ui, id) = open_tall();
    act(&mut ui, Action::ToggleMeshEdit);
    type_name(&mut ui, "smile");
    let slider = ui.get_by_role_and_label(Role::Slider, "Amount").rect();
    let at = |x: f32| slider.left_center() + vec2(slider.width() * x, 0.0);
    drag(&mut ui, at(0.3), at(0.8));
    let value = |ui: &Ui| with(ui, |doc| doc.get(id).unwrap().morphs()[0].value);
    let much = value(&ui);
    assert!(much > 0.5, "{much}");
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!((names(&ui, id), value(&ui)), (vec!["smile".to_owned()], much));
    act(&mut ui, Action::Undo);
    assert_eq!((names(&ui, id), value(&ui)), (vec!["tall".to_owned()], much));
    act(&mut ui, Action::Undo);
    assert_eq!(value(&ui), 0.0);

    // The same for the name of a clip and the box below it.
    act(&mut ui, Action::Enter(Workspace::Animate));
    act(&mut ui, Action::Animate(AnimAction::Shapes));
    ui.run();
    let clip = |ui: &Ui| with(ui, |doc| doc.rig_of(id).unwrap().1.clips()[0].clone());
    let was_looping = clip(&ui).loops;
    ui.get_by_label("Name of the clip").click();
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    ui.get_by_label("Name of the clip").type_text("talk");
    ui.run();
    click(&mut ui, "Repeats");
    assert_eq!((clip(&ui).name.as_str(), clip(&ui).loops), ("talk", !was_looping));
}
