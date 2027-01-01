//! Cuts at measured places, and the tools as they explain themselves.

mod common;

use common::*;
use eframe::egui::{Key, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::i18n::I18n;
use polyonga::mesh_edit::{Element, MeasuredCut};
use polyonga::panels::mesh_tools;
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::{Axis, Modifier, Shape};
use polyonga_core::{Lang, Object, Transform};

fn change(ui: &mut Ui, change: impl FnOnce(&mut MeasuredCut)) {
    change(ui.state_mut().editor.mesh_edit.as_mut().unwrap().cut.as_mut().expect("a cut has begun"));
    ui.run();
}

/// Different heights of the points, from low to high.
fn heights(ui: &Ui) -> Vec<f32> {
    let mut all: Vec<f32> = mesh(ui).positions.iter().map(|p| (p.y * 1000.0).round() / 1000.0).collect();
    all.sort_by(f32::total_cmp);
    all.dedup();
    all
}

#[test]
fn cuts_at_the_entered_distance() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    {
        // Twice as high in the world as in its own space, so meters are not its units.
        let mut session = shared.lock();
        let transform = Transform { scale: Vec3::new(1.0, 2.0, 1.0), ..Default::default() };
        let object = Object { transform, ..Object::new("wall", Some(Shape::Box(Default::default()))) };
        session.selection = vec![session.edit(|doc| doc.add(object)).unwrap()];
        ui.state_mut().editor.frame(&session);
    }
    ui.run();
    // Works right away, without switching to the points first.
    ui.key_press(Key::C);
    ui.run();
    change(&mut ui, |cut| {
        assert_eq!((cut.axis, cut.count), (Axis::Y, 1), "the longest side");
        assert!((cut.distance - 1.0).abs() < 1e-5, "its middle, in meters");
        (cut.distance, cut.count) = (0.6, 3);
    });
    shot(&mut ui, "measured_cut");
    assert_eq!(heights(&ui), [0.0, 1.0], "nothing is cut before the button");
    click(&mut ui, "Kes");
    assert_eq!(heights(&ui), [0.0, 0.3, 0.6, 0.9, 1.0]);
    assert!(check(&mesh(&ui)).is_clean());
    let edit = ui.state().editor.mesh_edit.as_ref().unwrap();
    assert_eq!((edit.element, edit.edges.len(), edit.cut.is_some()), (Element::Edge, 12, false));
    act(&mut ui, Action::Undo);
    assert_eq!(heights(&ui), [0.0, 1.0], "one step");
}

#[test]
fn divides_evenly_and_follows_the_mouse() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    ui.key_press(Key::C);
    ui.run();
    change(&mut ui, |cut| (cut.axis, cut.distance, cut.count) = (Axis::Y, 0.1, 3));
    click(&mut ui, "Divide evenly");
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!(heights(&ui), [0.0, 0.25, 0.5, 0.75, 1.0]);
    act(&mut ui, Action::Undo);

    // A click on the model places the cut, and dragging moves it.
    ui.key_press(Key::C);
    ui.run();
    change(&mut ui, |cut| (cut.axis, cut.from_end) = (Axis::Y, true));
    let place = at(&ui, Vec3::new(0.5, 0.7, 0.5));
    click_at(&mut ui, place);
    change(&mut ui, |cut| assert!((cut.distance - 0.3).abs() < 0.021, "{}", cut.distance));
    let lower = at(&ui, Vec3::new(0.5, 0.4, 0.5));
    drag(&mut ui, place, lower);
    change(&mut ui, |cut| assert!((cut.distance - 0.6).abs() < 0.021, "{}", cut.distance));
    ui.key_press(Key::Escape);
    ui.run();
    let edit = ui.state().editor.mesh_edit.as_ref().expect("only the cut is given up");
    assert!(edit.cut.is_none());
    assert_eq!(heights(&ui), [0.0, 1.0]);
}

#[test]
fn cuts_only_the_selected_faces() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    let front = (0..6).find(|&f| mesh(&ui).face_normal(f).z > 0.9).unwrap();
    ui.state_mut().editor.mesh_edit.as_mut().unwrap().faces = [front].into();
    ui.key_press(Key::C);
    ui.run();
    change(&mut ui, |cut| cut.axis = Axis::X);
    click(&mut ui, "Only the selected faces");
    click(&mut ui, "Cut");
    assert_eq!(mesh(&ui).faces.len(), 7);
    assert!(check(&mesh(&ui)).is_clean());
}

#[test]
fn tools_explain_themselves() {
    let missing = |keys: Vec<String>| {
        for key in keys {
            assert!(I18n::has(&key), "{key}");
        }
    };
    for element in Element::ALL {
        missing(mesh_tools(element).concat().iter().map(|id| format!("tip.{id}")).collect());
    }
    missing(Modifier::all().iter().map(|m| format!("tip.modifier.{}", m.kind())).collect());

    let mut ui = start(vec2(1360.0, 900.0), Lang::Tr, true);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    shot(&mut ui, "tools_nothing_selected");
    let front = at(&ui, Vec3::new(0.0, 0.5, 0.5));
    click_at(&mut ui, front);
    assert!(ui.query_by_role_and_label(Role::Button, "K\u{f6}pr\u{fc}le").is_none(), "rare tools are folded away");
    click(&mut ui, "Di\u{11f}er ara\u{e7}lar");
    ui.get_by_role_and_label(Role::Button, "K\u{f6}pr\u{fc}le");
    shot(&mut ui, "tools_all");
    act(&mut ui, Action::SetElement(Element::Edge));
    shot(&mut ui, "tools_edges");
}

#[test]
fn modifiers_are_chosen_by_their_pictures() {
    let mut ui = open();
    show_shapes(&mut ui);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    act(&mut ui, Action::ToggleMeshEdit);
    // The tab on the left has the same name.
    ui.query_all_by_role_and_label(Role::Button, "Add").last().unwrap().scroll_to_me();
    ui.run();
    ui.query_all_by_role_and_label(Role::Button, "Add").last().unwrap().click();
    ui.run();
    shot(&mut ui, "modifier_menu");
    click(&mut ui, "Taper");
    assert_eq!(ui.state().shared.lock().doc().objects()[0].modifiers.len(), 1);
    shot(&mut ui, "modifier_added");
}
