//! Spreading copies over a surface with the mouse.

mod common;

use common::*;
use eframe::egui::{Key, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::Action;
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::{Lang, Object, ObjectId, Transform};

/// A meadow with a tree next to it, which is selected.
fn meadow() -> (Ui, ObjectId) {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let part = ui.state().editor.library.find("nature/tree").unwrap().clone();
    let tree = {
        let mut session = shared.lock();
        let mut field = Object::new("field", Some(Shape::Box(BoxShape { size: vec3(24.0, 0.5, 18.0) })));
        field.colors = vec![9];
        session.edit(|doc| doc.add(field)).unwrap();
        let tree = session
            .edit(|doc| {
                let id = doc.add_part(&part, Vec3::ZERO, Lang::Tr)?;
                doc.set_transform(id, Transform::at(vec3(16.0, 0.0, 0.0)))?;
                Ok(id)
            })
            .unwrap();
        session.selection.clear();
        ui.state_mut().editor.frame(&session);
        session.selection = vec![tree];
        tree
    };
    ui.run();
    (ui, tree)
}

fn copies(ui: &Ui, tree: ObjectId) -> usize {
    ui.state().shared.lock().doc().linked_with(tree).len()
}

#[test]
fn a_click_covers_a_field_with_trees() {
    let (mut ui, tree) = meadow();
    let count = object_count(&ui);
    ui.key_press(Key::Y);
    ui.run();
    ui.get_by_label("\u{15e}imdi kaplanacak y\u{fc}zeye t\u{131}kla");
    let pos = at(&ui, vec3(-3.0, 0.5, 1.0));
    ui.hover_at(pos);
    ui.run();
    assert_eq!(ui.state().editor.scatter.as_ref().unwrap().places.len(), 40);
    shot(&mut ui, "scatter_preview");
    click_at(&mut ui, pos);
    assert_eq!(copies(&ui, tree), 41);
    shot(&mut ui, "scatter_made");

    // Other numbers change the same copies instead of adding more.
    let places = |ui: &Ui| {
        let session = ui.state().shared.lock();
        let ids = session.doc().linked_with(tree);
        ids.iter().map(|&id| session.doc().world_matrix(id).w_axis.truncate()).collect::<Vec<_>>()
    };
    let before = places(&ui);
    click(&mut ui, "Yeniden da\u{11f}\u{131}t");
    assert_eq!(copies(&ui, tree), 41);
    assert_ne!(places(&ui), before);
    ui.state_mut().editor.scatter.as_mut().unwrap().how.count = 12;
    click(&mut ui, "Yeniden da\u{11f}\u{131}t");
    assert_eq!(copies(&ui, tree), 13);
    click(&mut ui, "Uygula");
    assert!(ui.state().editor.scatter.is_none());
    let shared = ui.state().shared.clone();
    let group = shared.lock().selection.clone();
    assert_eq!(shared.lock().doc().children(Some(group[0])).count(), 12);

    act(&mut ui, Action::Undo);
    assert_eq!(object_count(&ui), count, "all of it is one step");
}

#[test]
fn cancel_takes_the_copies_back_and_other_changes_keep_them() {
    let (mut ui, tree) = meadow();
    let pos = at(&ui, vec3(-3.0, 0.5, 1.0));
    click(&mut ui, "Y\u{fc}zeye serp");
    click_at(&mut ui, pos);
    assert_eq!(copies(&ui, tree), 41);
    click(&mut ui, "Vazge\u{e7}");
    assert!(ui.state().editor.scatter.is_none());
    assert_eq!(copies(&ui, tree), 0);

    act(&mut ui, Action::ToggleScatter);
    click_at(&mut ui, pos);
    let shared = ui.state().shared.clone();
    shared.lock().edit(|doc| doc.get_mut(tree).map(|o| o.name = "oak".into())).unwrap();
    ui.run();
    assert!(ui.state().editor.scatter.is_none());
    assert_eq!(copies(&ui, tree), 41);
}
