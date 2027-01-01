//! Shape keys in the window: making them, mixing them and moving them in a clip.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::{Action, AnimAction};
use polyonga::morphing::{MorphAction, edited};
use polyonga::workspace::Workspace;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{Brush, Shape};
use polyonga_core::{Document, Evaluator, Lang, Object, ObjectId, project};

fn open_box(lang: Lang) -> (Ui, ObjectId) {
    let mut ui = start(vec2(1360.0, 840.0), lang, true);
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let shape = Shape::Box(BoxShape { size: Vec3::splat(2.0) });
    let id = session.edit(|doc| doc.add(Object::new("head", Some(shape)))).unwrap();
    session.edit(|doc| doc.add(Object::new("other", Some(shape_far())))).unwrap();
    session.selection = vec![id];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
    (ui, id)
}

fn shape_far() -> Shape {
    Shape::Box(BoxShape { size: Vec3::splat(0.2) })
}

fn act(ui: &mut Ui, action: Action) {
    ui.state_mut().editor.act(action);
    ui.run();
}

fn with<T>(ui: &Ui, f: impl FnOnce(&Document) -> T) -> T {
    f(ui.state().shared.lock().doc())
}

fn height(ui: &Ui, id: ObjectId) -> f32 {
    with(ui, |doc| Evaluator::default().bounds(doc, &[id]).max.y)
}

fn is_editing(ui: &Ui) -> bool {
    edited(&ui.state().shared.lock()).is_some()
}

/// Moves the upper points of the edited mesh, as dragging them does.
fn raise(ui: &mut Ui, id: ObjectId, by: f32) {
    let shared = ui.state().shared.clone();
    shared
        .lock()
        .edit(|doc| {
            let Some(Shape::Mesh(mesh)) = &mut doc.get_mut(id)?.shape else { panic!("no mesh") };
            let mut new = polyonga_core::geometry::Mesh::clone(mesh);
            new.positions.iter_mut().filter(|p| p.y > 1.0).for_each(|p| p.y += by);
            *mesh = new.into();
            Ok(())
        })
        .unwrap();
    ui.run();
}

#[test]
fn a_form_is_made_and_mixed() {
    let (mut ui, id) = open_box(Lang::Tr);
    shot(&mut ui, "morph_none");
    reach(&mut ui, "\u{15e}ekil anahtarlar\u{131}");
    shot(&mut ui, "morph_open");
    reach(&mut ui, "\u{15e}ekil anahtar\u{131} ekle");
    ui.run();
    assert!(is_editing(&ui) && ui.state().editor.mesh_edit.is_some());
    assert!(with(&ui, |doc| doc.get(id).unwrap().morphs()[0].name == "Bi\u{e7}im 1"));
    raise(&mut ui, id, 1.0);
    shot(&mut ui, "morph_editing");

    // Saving keeps the object at rest.
    let text = with(&ui, |doc| project::to_json(&doc.at_rest()).unwrap());
    assert!(project::from_json(&text).unwrap().edited_morph().is_none());

    click(&mut ui, "Bi\u{e7}im tamam");
    assert!(!is_editing(&ui) && ui.state().editor.mesh_edit.is_none());
    assert_eq!(height(&ui, id), 2.0);
    ui.get_by_role_and_label(Role::SpinButton, "Miktar");
    ui.state().shared.lock().edit(|doc| doc.set_morph(id, "Bi\u{e7}im 1", 0.5)).unwrap();
    ui.run();
    assert_eq!(height(&ui, id), 2.5);
    ui.get_by_role_and_label(Role::Button, "\u{15e}ekil anahtar\u{131} ekle").scroll_to_me();
    ui.run();
    shot(&mut ui, "morph_mixed");

    // The other tool works on the same form.
    act(&mut ui, Action::Morph(MorphAction::Edit(0)));
    ui.run();
    act(&mut ui, Action::SetBrush(Brush::Inflate));
    assert!(is_editing(&ui) && ui.state().editor.sculpt.is_some() && ui.state().editor.mesh_edit.is_none());
    ui.key_press(Key::Escape);
    ui.run();
    assert!(is_editing(&ui) && ui.state().editor.sculpt.is_none());
    ui.key_press(Key::Escape);
    ui.run();
    assert!(!is_editing(&ui));
    assert_eq!(ui.state().shared.lock().selection, [id]);
}

#[test]
fn undo_goes_through_the_changes_of_a_form() {
    let (mut ui, id) = open_box(Lang::En);
    act(&mut ui, Action::Morph(MorphAction::Add));
    ui.run();
    raise(&mut ui, id, 1.0);
    act(&mut ui, Action::Morph(MorphAction::Finish));
    let made = with(&ui, Document::clone);
    let revision = ui.state().shared.lock().revision();

    // Looking at a form without changing it leaves no step behind.
    act(&mut ui, Action::Morph(MorphAction::Edit(0)));
    ui.run();
    act(&mut ui, Action::Morph(MorphAction::Finish));
    assert_eq!(ui.state().shared.lock().revision(), revision);
    assert_eq!(with(&ui, Document::clone), made);

    act(&mut ui, Action::Undo);
    ui.run();
    assert!(is_editing(&ui), "back before the last change of the form");
    assert_eq!(height(&ui, id), 2.0);
    act(&mut ui, Action::Undo);
    ui.run();
    assert!(!is_editing(&ui) && ui.state().editor.mesh_edit.is_none());
    assert!(with(&ui, |doc| doc.get(id).unwrap().morphs().is_empty()));
    act(&mut ui, Action::Redo);
    ui.run();
    assert!(is_editing(&ui) && height(&ui, id) == 2.0);
    act(&mut ui, Action::Redo);
    ui.run();
    assert!(!is_editing(&ui));
    assert_eq!(with(&ui, Document::clone), made);
    act(&mut ui, Action::Morph(MorphAction::Edit(0)));
    ui.run();
    assert_eq!(height(&ui, id), 3.0);

    // Anything else that is selected ends it.
    let other = with(&ui, |doc| doc.objects().iter().find(|o| o.name == "other").unwrap().id);
    ui.state().shared.lock().selection = vec![other];
    ui.run();
    assert!(!is_editing(&ui));
    assert_eq!(height(&ui, id), 2.0);
    assert_eq!(ui.state().shared.lock().selection, [other]);
}

#[test]
fn copies_and_other_pages_end_the_editing() {
    let (mut ui, id) = open_box(Lang::En);
    act(&mut ui, Action::Morph(MorphAction::Add));
    ui.run();
    raise(&mut ui, id, 1.0);
    act(&mut ui, Action::ToggleMeshEdit);
    act(&mut ui, Action::Duplicate);
    ui.run();
    assert!(!is_editing(&ui));
    assert!(with(&ui, |doc| doc.objects().iter().filter(|o| o.morphs().len() == 1).count() == 2));
    ui.state().shared.lock().selection = vec![id];
    ui.run();
    act(&mut ui, Action::Morph(MorphAction::Edit(0)));
    ui.run();
    assert!(is_editing(&ui));
    act(&mut ui, Action::Enter(Workspace::Color));
    ui.run();
    assert!(!is_editing(&ui) && ui.state().editor.workspace == Workspace::Color);
}

#[test]
fn forms_move_in_a_clip() {
    let (mut ui, id) = open_box(Lang::Tr);
    act(&mut ui, Action::Morph(MorphAction::Add));
    ui.run();
    raise(&mut ui, id, 1.0);
    act(&mut ui, Action::Morph(MorphAction::Finish));
    ui.state().shared.lock().edit(|doc| doc.rename_morph(id, "Bi\u{e7}im 1", "smileLeft")).unwrap();
    act(&mut ui, Action::Enter(Workspace::Animate));
    shot(&mut ui, "morph_no_clip");
    click(&mut ui, "\u{15e}ekil anahtarlar\u{131}n\u{131} canland\u{131}r");
    let root = with(&ui, |doc| doc.rig_of(id).unwrap().0);
    ui.state_mut().editor.animating.seek(12.0);
    ui.run();
    let shared = ui.state().shared.clone();
    let set = |ui: &mut Ui, value: f32| {
        let mut session = shared.lock();
        ui.state_mut().editor.change_pose(&mut session, false, |rig| rig.set_shape("smileLeft", value)).unwrap();
        drop(session);
        ui.run();
    };
    set(&mut ui, 1.0);
    shot(&mut ui, "morph_clip");
    let clip = || shared.lock().doc().rig_of(id).unwrap().1.clips()[0].clone();
    let keys: Vec<(u32, f32)> = clip().tracks()[0].keys().iter().map(|k| (k.frame, k.shift.x)).collect();
    assert_eq!(keys, [(0, 0.0), (12, 1.0)], "it begins with the value of the model");
    let top = |ui: &mut Ui| {
        let session = shared.lock();
        let parts = ui.state_mut().editor.scene(&session).iter().filter(|i| i.id == id);
        parts.map(|i| i.bounds().max.y).fold(0.0, f32::max)
    };
    assert_eq!(top(&mut ui), 3.0);
    ui.state_mut().editor.animating.seek(0.0);
    ui.run();
    assert_eq!(top(&mut ui), 2.0);

    // Without automatic keys the value waits for the button.
    ui.state_mut().editor.animating.is_auto = false;
    ui.state_mut().editor.animating.seek(20.0);
    ui.run();
    set(&mut ui, 0.5);
    assert_eq!((clip().tracks()[0].keys().len(), top(&mut ui)), (2, 2.5));
    act(&mut ui, Action::Animate(AnimAction::Key));
    assert_eq!(clip().tracks()[0].keys().len(), 3);

    // Keys can be copied to another frame.
    ui.state_mut().editor.animating.keys = vec![(clip().tracks()[0].bone, 12)];
    ui.key_press_modifiers(Modifiers::NONE, Key::ArrowRight);
    ui.run();
    act(&mut ui, Action::Copy);
    let copied = ui.state().editor.clipboard.clone();
    ui.state_mut().editor.animating.seek(5.0);
    act(&mut ui, Action::Paste(copied));
    assert_eq!(clip().tracks()[0].key(5).unwrap().shift.x, 1.0);
    shot(&mut ui, "morph_keys");
    assert_eq!(with(&ui, |doc| doc.morph_names(root).len()), 1);
}
