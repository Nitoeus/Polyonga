//! Selecting more or similar faces, and showing one part of the model alone.

mod common;

use common::*;
use eframe::egui::{Key, vec2};
use egui_kittest::kittest::Queryable;
use glam::vec3;
use polyonga::actions::Action;
use polyonga::mesh_edit::Element;
use polyonga_core::geometry::{BooleanOp, MeshOp, Shape};
use polyonga_core::{Lang, Object, ObjectId, Transform};

fn faces(ui: &Ui) -> usize {
    ui.state().editor.mesh_edit.as_ref().unwrap().faces.len()
}

#[test]
fn changes_the_selection() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    for _ in 0..2 {
        act(&mut ui, Action::SelectAll);
        let all = (0..mesh(&ui).faces.len()).collect();
        act(&mut ui, Action::Mesh(MeshOp::SubdivideFaces { faces: all }));
    }
    assert_eq!(mesh(&ui).faces.len(), 96);
    let top = (0..96).find(|&f| mesh(&ui).face_normal(f).y > 0.9).unwrap();
    let edit = ui.state_mut().editor.mesh_edit.as_mut().unwrap();
    edit.clear();
    edit.faces.insert(top);
    ui.run();
    ui.key_press(Key::Period);
    ui.run();
    let grown = faces(&ui);
    assert!(grown > 5, "{grown}");
    ui.key_press(Key::Comma);
    ui.run();
    assert_eq!(faces(&ui), 1);
    reach(&mut ui, "Se\u{e7}imi de\u{11f}i\u{15f}tir");
    ui.get_by_label("B\u{fc}t\u{fc}n par\u{e7}a").scroll_to_me();
    ui.run();
    reach(&mut ui, "Ayn\u{131} y\u{f6}n");
    assert_eq!(faces(&ui), 16);
    shot(&mut ui, "choose_panel");
    ui.key_press(Key::U);
    ui.run();
    assert_eq!(faces(&ui), 96);
}

fn add(ui: &mut Ui, name: &str, x: f32) -> ObjectId {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut object = Object::new(name, Some(Shape::Box(Default::default())));
    object.transform = Transform::at(vec3(x, 0.0, 0.0));
    session.edit(|doc| doc.add(object)).unwrap()
}

fn shown(ui: &mut Ui) -> usize {
    let shared = ui.state().shared.clone();
    let session = shared.lock();
    ui.state_mut().editor.scene(&session).iter().filter(|i| !i.is_operand).count()
}

#[test]
fn shows_one_part_alone() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let ids = [-2.0, 0.0, 2.0].map(|x| add(&mut ui, "box", x));
    let shared = ui.state().shared.clone();
    ui.key_press(Key::S);
    ui.run();
    assert!(ui.state().editor.alone.is_none(), "nothing is selected");
    shared.lock().selection = vec![ids[1]];
    ui.key_press(Key::S);
    ui.run();
    assert_eq!(shown(&mut ui), 1);
    assert!(!shared.lock().doc().objects().iter().any(|o| !o.visible), "the project stays as it is");
    shot(&mut ui, "alone");
    // Clicks do not reach what is hidden, but new shapes are in sight.
    ui.state_mut().editor.camera.distance *= 3.0;
    ui.run();
    let pos = at(&ui, vec3(2.0, 0.5, 0.5));
    click_at(&mut ui, pos);
    assert!(shared.lock().selection.is_empty());
    act(&mut ui, Action::SelectAll);
    assert_eq!(shared.lock().selection, vec![ids[1]]);
    let new = add(&mut ui, "new", 4.0);
    ui.run();
    assert_eq!(shown(&mut ui), 2);
    click(&mut ui, "Hepsini g\u{f6}ster");
    assert_eq!(shown(&mut ui), 4);

    // A hole shows nothing without its wall.
    shared.lock().edit(|doc| doc.boolean(ids[0], new, BooleanOp::Subtract)).unwrap();
    shared.lock().selection = vec![new];
    ui.key_press(Key::S);
    ui.run();
    assert_eq!(shown(&mut ui), 1);
    act(&mut ui, Action::New);
    assert!(ui.state().editor.alone.is_some(), "still the same project until the question is answered");
}

#[test]
fn a_part_of_a_group_can_be_shown_alone() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let ids = [-2.0, 0.0, 2.0].map(|x| add(&mut ui, "box", x));
    let shared = ui.state().shared.clone();
    let group = shared.lock().edit(|doc| doc.group(&ids[..2], "group", vec3(0.0, 0.0, 0.0))).unwrap();
    shared.lock().selection = vec![ids[1]];
    act(&mut ui, Action::ToggleAlone);
    assert_eq!(shown(&mut ui), 1);

    // Not the group, whose other parts nobody sees.
    act(&mut ui, Action::SelectAll);
    assert_eq!(shared.lock().selection, [ids[1]]);
    shared.lock().selection.clear();
    let pos = at(&ui, vec3(0.0, 0.5, 0.5));
    click_at(&mut ui, pos);
    assert_eq!(shared.lock().selection, [ids[1]]);

    // What comes back after an undo is in sight again.
    let hidden = |ui: &Ui| ui.state().editor.alone.clone().unwrap();
    let before = hidden(&ui);
    ui.run();
    assert!(std::sync::Arc::ptr_eq(&before, &hidden(&ui)), "the scene is not drawn again without a reason");
    shared.lock().edit(|doc| doc.delete(&[ids[2]])).unwrap();
    ui.run();
    assert!(shared.lock().undo());
    ui.run();
    assert_eq!(shown(&mut ui), 2);

    act(&mut ui, Action::ToggleAlone);
    shared.lock().selection.clear();
    click_at(&mut ui, pos);
    assert_eq!(shared.lock().selection, [group]);
}

#[test]
fn an_ai_can_open_another_project_at_any_time() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    let doc = ui.state().shared.lock().doc().clone();
    act(&mut ui, Action::ToggleAlone);
    assert!(ui.state().editor.mesh_edit.is_some() && ui.state().editor.alone.is_some());
    // The same numbers stand for something else now.
    ui.state().shared.lock().open(doc, None);
    ui.run();
    assert!(ui.state().editor.mesh_edit.is_none() && ui.state().editor.alone.is_none());
}

#[test]
fn hidden_copies_stay_hidden_when_they_get_new_parts() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let leg = add(&mut ui, "leg", 0.0);
    let table = shared.lock().edit(|doc| doc.group(&[leg], "table", vec3(0.0, 0.0, 0.0))).unwrap();
    let copy = shared.lock().edit(|doc| doc.duplicate_linked(&[table])).unwrap()[0];
    shared.lock().selection = vec![table];
    act(&mut ui, Action::ToggleAlone);
    assert_eq!(shown(&mut ui), 1);
    for _ in 0..2 {
        shared.lock().edit(|doc| doc.duplicate(&[leg])).unwrap();
        ui.run();
        assert_eq!(shown(&mut ui), 2);
        assert!(shared.lock().undo());
        ui.run();
        assert_eq!(shown(&mut ui), 1);
    }
    assert!(shared.lock().redo());
    ui.run();
    assert_eq!(shown(&mut ui), 2);
    act(&mut ui, Action::SelectAll);
    assert_eq!(shared.lock().selection, [table]);

    // The other way round, inside of the copy.
    act(&mut ui, Action::ToggleAlone);
    let inside = shared.lock().doc().children(Some(copy)).next().unwrap().id;
    shared.lock().selection = vec![inside];
    act(&mut ui, Action::ToggleAlone);
    shared.lock().edit(|doc| doc.duplicate(&[inside])).unwrap();
    ui.run();
    assert_eq!(shown(&mut ui), 2, "what is worked on is seen");
}

#[test]
fn a_drag_ends_with_its_project() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let id = add(&mut ui, "box", 0.0);
    let shared = ui.state().shared.clone();
    let doc = shared.lock().doc().clone();
    ui.run();
    let from = at(&ui, vec3(0.0, 0.5, 0.5));
    let place = |ui: &Ui| ui.state().shared.lock().doc().get(id).unwrap().transform.position;
    let pull = |ui: &mut Ui, x: f32| {
        ui.hover_at(from + vec2(x, 0.0));
        ui.step();
    };
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    (1..5).for_each(|i| pull(&mut ui, i as f32 * 20.0));
    assert!(place(&ui).length() > 0.1, "it is dragged");
    shared.lock().open(doc, None);
    (5..9).for_each(|i| pull(&mut ui, i as f32 * 20.0));
    ui.drop_at(from);
    ui.run();
    assert_eq!(place(&ui), vec3(0.0, 0.0, 0.0));
    assert!(!shared.lock().is_dirty());
}
