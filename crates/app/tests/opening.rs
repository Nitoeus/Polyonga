//! Doors and windows that are cut with the mouse, and edges that slide.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::Action;
use polyonga::mesh_edit::Element;
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::geometry::{MeshOp, Shape};
use polyonga_core::{Hole, HoleKind, Lang, Object, ObjectId};

const FRONT: f32 = 0.1;

/// A wall that is looked at from the front, slightly from the side.
fn wall(lang: Lang, size: Vec3) -> (Ui, ObjectId) {
    let mut ui = start(vec2(1360.0, 840.0), lang, true);
    let shared = ui.state().shared.clone();
    let id = {
        let mut session = shared.lock();
        let object = Object::new("wall", Some(Shape::Box(BoxShape { size })));
        let id = session.edit(|doc| doc.add(object)).unwrap();
        session.selection = vec![id];
        ui.state_mut().editor.frame(&session);
        id
    };
    act(&mut ui, Action::Look(18.0, 12.0));
    (ui, id)
}

fn volume(ui: &Ui, id: ObjectId) -> f32 {
    let session = ui.state().shared.lock();
    let mut evaluator = polyonga_core::Evaluator::default();
    let result = evaluator.object(session.doc(), id);
    assert!(check(&result.mesh).is_clean());
    result.mesh.volume()
}

fn hover(ui: &mut Ui, point: Vec3) {
    let pos = at(ui, point);
    ui.hover_at(pos);
    ui.run();
}

fn shown(ui: &Ui) -> Hole {
    ui.state().editor.hole.as_ref().expect("the tool is in use").hole()
}

#[test]
fn a_click_opens_a_door() {
    let (mut ui, id) = wall(Lang::Tr, vec3(4.0, 2.6, FRONT * 2.0));
    click(&mut ui, "Delik a\u{e7}");
    hover(&mut ui, vec3(-0.9, 1.3, FRONT));
    let spot = ui.state().editor.hole.as_ref().unwrap().spot.clone().expect("a preview");
    assert!(spot.fits && spot.gaps()[2] == 0.0, "doors stand on the ground: {spot:?}");
    shot(&mut ui, "hole_door");
    let pos = at(&ui, vec3(-0.9, 1.3, FRONT));
    click_at(&mut ui, pos);
    let expected = 4.0 * 2.6 * 0.2 - 0.9 * 2.0 * 0.2;
    assert!((volume(&ui, id) - expected).abs() < 1e-3, "{}", volume(&ui, id));
    assert!(ui.state().editor.hole.is_none(), "one click, one door");
    let selection = ui.state().shared.lock().selection.clone();
    assert!(selection.len() == 1 && selection[0] != id, "the hole can be changed right away");
    shot(&mut ui, "hole_cut");

    // Without the hole the wall is whole again.
    ui.key_press(Key::Delete);
    ui.run();
    assert!((volume(&ui, id) - 4.0 * 2.6 * 0.2).abs() < 1e-3);
}

#[test]
fn shift_cuts_several_and_escape_ends() {
    let (mut ui, id) = wall(Lang::En, vec3(6.0, 3.0, FRONT * 2.0));
    ui.key_press(Key::H);
    ui.run();
    click(&mut ui, "Window");
    for x in [-1.8, 0.0, 1.8] {
        let pos = at(&ui, vec3(x, 1.6, FRONT));
        ui.hover_at(pos);
        ui.run();
        ui.event(Event::ModifiersChanged(Modifiers::SHIFT));
        click_at(&mut ui, pos);
        ui.event(Event::ModifiersChanged(Modifiers::NONE));
    }
    assert_eq!(object_count(&ui), 4);
    let expected = 6.0 * 3.0 * 0.2 - 3.0 * 1.2 * 1.0 * 0.2;
    assert!((volume(&ui, id) - expected).abs() < 1e-3, "{}", volume(&ui, id));
    click(&mut ui, "Arched");
    hover(&mut ui, vec3(1.8, 0.4, FRONT));
    shot(&mut ui, "hole_arched");
    ui.key_press(Key::Escape);
    ui.run();
    assert!(ui.state().editor.hole.is_none());
    act(&mut ui, Action::Undo);
    assert_eq!(object_count(&ui), 3, "every hole is one step");
}

#[test]
fn typed_sizes_are_kept_and_too_large_ones_are_refused() {
    let (mut ui, id) = wall(Lang::En, Vec3::ONE);
    ui.key_press(Key::H);
    ui.run();
    assert_eq!(shown(&ui).height, 2.0);
    hover(&mut ui, vec3(0.0, 0.5, 0.5));
    assert!(shown(&ui).height <= 0.8, "small walls get small doors");
    let tool = ui.state_mut().editor.hole.as_mut().unwrap();
    let hole = Hole { width: 0.5, height: 1.4, ..tool.hole() };
    tool.change(hole);
    ui.run();
    assert_eq!(shown(&ui).height, 1.4);
    shot(&mut ui, "hole_too_large");
    let pos = at(&ui, vec3(0.0, 0.5, 0.5));
    click_at(&mut ui, pos);
    assert_eq!(object_count(&ui), 1);
    let tool = ui.state_mut().editor.hole.as_mut().expect("the size can be changed now");
    tool.change(Hole { kind: HoleKind::Door, width: 0.5, height: 0.5, lift: None, depth: Some(0.2) });
    ui.run();
    click_at(&mut ui, pos);
    assert!((volume(&ui, id) - (1.0 - 0.25 * 0.2)).abs() < 1e-3, "{}", volume(&ui, id));
}

#[test]
fn other_modes_end_the_tool() {
    let (mut ui, id) = wall(Lang::En, vec3(4.0, 3.0, 0.2));
    act(&mut ui, Action::ToggleMeshEdit);
    act(&mut ui, Action::ToggleHole);
    assert!(ui.state().editor.mesh_edit.is_none() && ui.state().editor.hole.is_some());
    ui.state().shared.lock().selection = vec![id];
    act(&mut ui, Action::ToggleMeshEdit);
    assert!(ui.state().editor.mesh_edit.is_some() && ui.state().editor.hole.is_none());
    act(&mut ui, Action::ToggleHole);
    click(&mut ui, "Cancel");
    assert!(ui.state().editor.hole.is_none());
}

#[test]
fn edges_slide_with_the_arrow() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Edge);
    let vertical = {
        let mesh = mesh(&ui);
        let at = |v: u32| mesh.positions[v as usize];
        mesh.faces.iter().flat_map(|f| f.edges()).find(|&(a, b)| at(b).y - at(a).y > 0.5).unwrap()
    };
    act(&mut ui, Action::Mesh(MeshOp::LoopCut { edge: vertical, position: 0.4 }));
    let ring: Vec<(u32, u32)> = {
        let mesh = mesh(&ui);
        let is_at = |v: u32| (mesh.positions[v as usize].y - 0.4).abs() < 1e-4;
        let edges = mesh.faces.iter().flat_map(|f| f.edges()).filter(|&(a, b)| a < b);
        edges.filter(|&(a, b)| is_at(a) && is_at(b)).collect()
    };
    assert_eq!(ring.len(), 4);
    ui.state_mut().editor.mesh_edit.as_mut().unwrap().edges = ring.into_iter().collect();
    ui.run();
    click(&mut ui, "Kenar kayd\u{131}r");
    let height = |ui: &Ui| {
        let mesh = mesh(ui);
        mesh.positions.iter().map(|p| p.y).filter(|y| (0.01..0.99).contains(y)).sum::<f32>() / 4.0
    };
    assert!((height(&ui) - 0.55).abs() < 1e-4, "{}", height(&ui));
    shot(&mut ui, "edges_slide");
    assert!(ui.query_all_by_label("Konum %").next().is_some(), "the amount can be typed");

    // The arrow goes to the other side too, where the way is shorter.
    let grip = ui.state().editor.mesh_edit.as_ref().unwrap().adjust.as_ref().unwrap().grip.unwrap();
    let from = grip.at(0.25).0;
    let start = at(&ui, from) + (at(&ui, from + Vec3::Y * 0.1) - at(&ui, from)).normalized() * 45.0;
    let way = at(&ui, from - Vec3::Y * 0.35) - at(&ui, from);
    drag(&mut ui, start, start + way);
    assert!((height(&ui) - 0.2).abs() < 0.03, "{}", height(&ui));
    act(&mut ui, Action::Undo);
    assert!((height(&ui) - 0.4).abs() < 1e-4, "one step");
}
