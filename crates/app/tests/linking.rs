//! Copies that change together, in the window.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable;
use glam::vec3;
use polyonga::actions::Action;
use polyonga::editor::LeftTab;
use polyonga_core::geometry::MeshOp;
use polyonga_core::{Lang, ObjectId, Transform};

fn linked(ui: &Ui, id: ObjectId) -> usize {
    ui.state().shared.lock().doc().linked_with(id).len()
}

#[test]
fn windows_of_a_house_change_together() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let first = {
        let mut session = shared.lock();
        let part = ui.state().editor.library.find("building/wall_window").unwrap().clone();
        let id = session.edit(|doc| doc.add_part(&part, glam::Vec3::ZERO, Lang::Tr)).unwrap();
        session.selection = vec![id];
        id
    };
    let ctrl_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    for i in 1..6 {
        ui.key_press_modifiers(ctrl_shift, Key::D);
        ui.run();
        let mut session = shared.lock();
        let id = session.selection[0];
        let place = vec3((i % 3) as f32 * 2.6, (i / 3) as f32 * 3.0, 0.0);
        session.edit(|doc| doc.set_transform(id, Transform::at(place))).unwrap();
    }
    assert_eq!(linked(&ui, first), 6);
    {
        let mut session = shared.lock();
        session.selection = vec![first];
        let bounds = ui.state_mut().editor.model_bounds(&session);
        ui.state_mut().editor.camera.frame(bounds, 1.0);
    }
    ui.state_mut().editor.left_tab = LeftTab::Scene;
    ui.run();
    ui.get_by_label_contains("6 ba\u{11f}l\u{131} kopya");
    shot(&mut ui, "linked_copies");

    // One is edited, and all get it in one step.
    let count = |ui: &Ui| ui.state().shared.lock().doc().objects().len();
    let before = count(&ui);
    act(&mut ui, Action::DropToGround);
    assert_eq!(count(&ui), before);
    click(&mut ui, "Hepsini se\u{e7}");
    assert_eq!(shared.lock().selection.len(), 6);
    shared.lock().selection = vec![first];
    ui.run();
    click(&mut ui, "Ba\u{11f}\u{131} kopar");
    assert_eq!(linked(&ui, first), 0);
    let left = shared.lock().doc().children(None).nth(1).unwrap().id;
    assert_eq!(linked(&ui, left), 5);
}

#[test]
fn editing_faces_tells_about_the_copies() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    edit(&mut ui, polyonga_core::geometry::Shape::Box(Default::default()), vec![], polyonga::mesh_edit::Element::Face);
    act(&mut ui, Action::ToggleMeshEdit);
    let shared = ui.state().shared.clone();
    let first = shared.lock().selection[0];
    ui.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::D);
    ui.run();
    let second = shared.lock().selection[0];
    shared.lock().edit(|doc| doc.set_transform(second, Transform::at(vec3(1.6, 0.0, 0.0)))).unwrap();
    act(&mut ui, Action::ToggleMeshEdit);
    ui.get_by_label_contains("1 ba\u{11f}l\u{131} kopya da de\u{11f}i\u{15f}iyor");
    let top = (0..6).find(|&f| mesh(&ui).face_normal(f).y > 0.9).unwrap();
    ui.state_mut().editor.mesh_edit.as_mut().unwrap().faces.insert(top);
    act(&mut ui, Action::Mesh(MeshOp::InsetFaces { faces: vec![top], amount: 0.2, together: false }));
    act(&mut ui, Action::Mesh(MeshOp::ExtrudeFaces { faces: vec![top], distance: 0.5 }));
    {
        let session = shared.lock();
        let bounds = ui.state_mut().editor.model_bounds(&session);
        ui.state_mut().editor.camera.frame(bounds, 1.0);
    }
    ui.run();
    shot(&mut ui, "linked_editing");
    let session = shared.lock();
    let [a, b] = [first, second].map(|id| session.doc().get(id).unwrap().shape.clone());
    assert_eq!(a, b);
}
