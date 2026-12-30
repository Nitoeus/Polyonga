//! Snapping, symmetry, aligning and measuring with the mouse.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::mesh_edit::{Element, Picked};
use polyonga::settings::SnapTo;
use polyonga_core::geometry::{Axis, Face, Mesh, Plane, Shape};
use polyonga_core::{Lang, Object, ObjectId, Transform};

fn add(ui: &mut Ui, position: Vec3, scale: Vec3, shape: Shape) -> ObjectId {
    let shared = ui.state().shared.clone();
    let mut object = Object::new("thing", Some(shape));
    object.transform = Transform { scale, ..Transform::at(position) };
    let id = shared.lock().edit(|doc| doc.add(object)).unwrap();
    ui.run();
    id
}

fn select(ui: &mut Ui, ids: &[ObjectId]) {
    ui.state().shared.lock().selection = ids.to_vec();
    ui.run();
}

fn frame_all(ui: &mut Ui) {
    let all: Vec<_> = ui.state().shared.lock().doc().objects().iter().map(|o| o.id).collect();
    select(ui, &all);
    act(ui, Action::Frame);
    // Leaves room for the panels at the edges.
    ui.state_mut().editor.camera.distance *= 1.6;
    select(ui, &[]);
}

fn position(ui: &Ui, id: ObjectId) -> Vec3 {
    ui.state().shared.lock().doc().get(id).unwrap().transform.position
}

fn snap_to(ui: &mut Ui, points: bool, edges: bool, faces: bool) {
    ui.state_mut().editor.settings.snap_to = SnapTo { grid: true, points, edges, faces };
}

/// Drags without letting go, takes a picture and then ends the drag.
fn drag_with_shot(ui: &mut Ui, from: eframe::egui::Pos2, to: eframe::egui::Pos2, name: &str) {
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    for i in 1..=6 {
        ui.hover_at(from + (to - from) * (i as f32 / 6.0));
        ui.step();
    }
    ui.step();
    shot(ui, name);
    ui.drop_at(to);
    ui.run();
}

#[test]
fn objects_snap_to_corners_and_surfaces() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let table = add(&mut ui, Vec3::ZERO, vec3(2.0, 0.63, 2.0), Shape::Box(Default::default()));
    let cup = add(&mut ui, vec3(2.4, 0.0, 0.9), Vec3::splat(0.5), Shape::Box(Default::default()));
    frame_all(&mut ui);
    snap_to(&mut ui, true, false, false);
    // Held at its upper front corner, the small box lands with it on the corner of the table.
    let (corner, goal) = (at(&ui, vec3(2.65, 0.5, 1.15)), at(&ui, vec3(1.0, 0.63, 1.0)));
    let held = corner + vec2(-3.0, 3.0);
    drag_with_shot(&mut ui, held, goal + vec2(3.0, -4.0), "snap_point");
    let moved = position(&ui, cup);
    assert!(moved.distance(vec3(0.75, 0.13, 0.75)) < 1e-3, "{moved}");
    act(&mut ui, Action::Undo);
    assert_eq!(position(&ui, cup), vec3(2.4, 0.0, 0.9), "one step");

    // On the table it stands on the surface. Without a selection no arrow is in the way.
    select(&mut ui, &[]);
    snap_to(&mut ui, false, false, true);
    let (middle, top) = (at(&ui, vec3(2.4, 0.25, 1.15)), at(&ui, vec3(0.2, 0.63, 0.1)));
    drag_with_shot(&mut ui, middle, top, "snap_face");
    let moved = position(&ui, cup);
    assert!((moved.y - 0.63).abs() < 1e-3 && moved.x.abs() < 0.8 && moved.z.abs() < 0.8, "{moved}");
    act(&mut ui, Action::Undo);
    select(&mut ui, &[]);

    // Ctrl switches snapping off, so it stays on the ground.
    let keys = Modifiers::COMMAND;
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: keys };
    for event in [
        Event::PointerMoved(middle),
        button(middle, true),
        Event::PointerMoved(middle.lerp(top, 0.5)),
        Event::PointerMoved(top),
        button(top, false),
    ] {
        ui.event_modifiers(event, keys);
        ui.step();
    }
    ui.run();
    assert!(position(&ui, cup).x < 2.0, "it did move");
    assert_eq!(position(&ui, cup).y, 0.0);
    assert_eq!(position(&ui, table), Vec3::ZERO);
}

#[test]
fn arrows_snap_to_the_height_of_an_edge() {
    let mut ui = open();
    add(&mut ui, Vec3::ZERO, vec3(1.0, 0.83, 1.0), Shape::Box(Default::default()));
    let cup = add(&mut ui, vec3(1.6, 0.0, 0.0), Vec3::splat(0.4), Shape::Box(Default::default()));
    frame_all(&mut ui);
    select(&mut ui, &[cup]);
    snap_to(&mut ui, false, true, false);
    let origin = at(&ui, vec3(1.6, 0.0, 0.0));
    let up = at(&ui, vec3(1.6, 0.1, 0.0));
    let arrow = origin + (up - origin).normalized() * 70.0;
    let edge = at(&ui, vec3(0.2, 0.83, 0.5));
    drag_with_shot(&mut ui, arrow, edge, "snap_edge");
    let moved = position(&ui, cup);
    assert!(moved.distance(vec3(1.6, 0.83, 0.0)) < 1e-3, "only the height changes: {moved}");
}

#[test]
fn a_point_moves_freely_onto_another() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Vertex);
    snap_to(&mut ui, true, false, false);
    let start = mesh(&ui);
    let find = |goal: Vec3| start.positions.iter().position(|p| p.distance(goal) < 1e-4).unwrap() as u32;
    let (from, to) = (vec3(0.5, 1.0, 0.5), vec3(-0.5, 1.0, 0.5));
    let v = find(from);
    let pos = at(&ui, from);
    click_at(&mut ui, pos);
    assert!(ui.state().editor.mesh_edit.as_ref().unwrap().verts.contains(&v));
    let goal = at(&ui, to);
    drag(&mut ui, pos, goal + vec2(4.0, 3.0));
    assert!(mesh(&ui).positions[v as usize].distance(to) < 1e-4);
}

#[test]
fn both_sides_are_edited_at_once() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Vertex);
    let plane = Plane { axis: Axis::X, at: 0.0 };
    let is_symmetric = |ui: &Ui| plane.twins(&mesh(ui)).iter().all(Option::is_some);
    let corner = at(&ui, vec3(0.5, 1.0, 0.5));
    click_at(&mut ui, corner);
    click(&mut ui, "X");
    assert_eq!(ui.state().editor.mesh_edit.as_ref().unwrap().symmetry, Some(plane));
    let up = at(&ui, vec3(0.5, 1.1, 0.5));
    let arrow = corner + (up - corner).normalized() * 70.0;
    drag_with_shot(&mut ui, arrow, arrow + (up - corner).normalized() * 110.0, "symmetry_drag");
    let heights: Vec<f32> = mesh(&ui).positions.iter().map(|p| p.y).filter(|y| *y > 1.1).collect();
    assert_eq!(heights.len(), 2);
    assert!(is_symmetric(&ui));
    shot(&mut ui, "symmetry");

    // Without symmetry one side changes alone; the button repairs it.
    act(&mut ui, Action::Symmetry(None));
    act(&mut ui, Action::Nudge(Vec3::Y));
    assert!(!is_symmetric(&ui));
    let changed = mesh(&ui).bounds().max.y;
    click(&mut ui, "X");
    shot(&mut ui, "symmetry_broken");
    click(&mut ui, "Yarıyı öbür yana kopyala");
    assert!(is_symmetric(&ui));
    assert_eq!(mesh(&ui).bounds().max.y, changed, "the half with the selection stays");
    // The amount of a step can still be changed, on both sides.
    act(&mut ui, Action::SetElement(Element::Face));
    let side = (0..6).find(|&f| mesh(&ui).face_normal(f).x > 0.99).unwrap();
    ui.state_mut().editor.mesh_edit.as_mut().unwrap().pick(Some(Picked::Face(side)), false);
    ui.run();
    ui.key_press(Key::X);
    ui.run();
    assert!(is_symmetric(&ui) && (mesh(&ui).bounds().size().x - 1.5).abs() < 1e-4);
}

#[test]
fn things_line_up_and_get_a_size() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let ids: Vec<_> = [(-1.2, 0.0), (0.1, 0.4), (1.6, 0.9)]
        .into_iter()
        .map(|(x, y)| add(&mut ui, vec3(x, y, 0.0), Vec3::splat(0.6), Shape::Box(Default::default())))
        .collect();
    frame_all(&mut ui);
    select(&mut ui, &ids);
    shot(&mut ui, "align");
    click(&mut ui, "Alta hizala");
    assert!(ids.iter().all(|&id| position(&ui, id).y.abs() < 1e-5));
    click(&mut ui, "Eşit dağıt (X)");
    assert!((position(&ui, ids[1]).x - 0.2).abs() < 1e-5);
    select(&mut ui, &ids[..2]);
    assert_eq!(
        polyonga::commands::Command::get("align.x_spread").needs.missing(&ui.state().editor, &ui.state().shared.lock()),
        Some("need.three")
    );

    select(&mut ui, &ids[..1]);
    let field = ui.get_by_role_and_label(Role::SpinButton, "Boyut (m) Y");
    field.click();
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    ui.event(Event::Text("1.8".into()));
    ui.key_press(Key::Enter);
    ui.run();
    let scale = ui.state().shared.lock().doc().get(ids[0]).unwrap().transform.scale;
    assert!((scale - vec3(0.6, 1.8, 0.6)).abs().max_element() < 1e-4, "{scale}");
    shot(&mut ui, "size");
}

#[test]
fn clicks_measure_distances_and_angles() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    add(&mut ui, Vec3::ZERO, vec3(2.0, 1.0, 1.5), Shape::Box(Default::default()));
    frame_all(&mut ui);
    ui.key_press(Key::M);
    ui.run();
    assert_eq!(ui.state().editor.tool, Tool::Measure);
    let places = [vec3(-1.0, 1.0, 0.75), vec3(1.0, 1.0, 0.75), vec3(1.0, 0.0, 0.75)];
    for place in places {
        let pos = at(&ui, place) + vec2(3.0, 2.0);
        click_at(&mut ui, pos);
    }
    shot(&mut ui, "measure");
    let measured = ui.state().editor.measured.clone();
    assert!(measured.len() == 3 && measured.iter().zip(places).all(|(a, b)| a.distance(b) < 1e-4), "{measured:?}");
    assert!(ui.state().shared.lock().selection.is_empty(), "measuring selects nothing");
    ui.key_press(Key::Escape);
    ui.run();
    assert!(ui.state().editor.measured.is_empty());
}

#[test]
fn the_magnet_menu_has_all_targets() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    add(&mut ui, Vec3::ZERO, Vec3::ONE, Shape::Box(Default::default()));
    ui.get_by_role_and_label(Role::ComboBox, "Izgara (m)").click();
    ui.run();
    for name in ["Nokta", "Yüzey"] {
        ui.get_by_label(name).click();
        ui.run();
    }
    shot(&mut ui, "snap_menu");
    let expected = SnapTo { grid: true, points: true, edges: false, faces: true };
    assert_eq!(ui.state().editor.settings.snap_to, expected);
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn snapping_to_a_large_mesh_is_quick() {
    use std::time::Instant;
    let mut ui = open();
    let side = 317;
    let mut large = Mesh::default();
    for i in 0..(side + 1) * (side + 1) {
        let (x, z) = ((i % (side + 1)) as f32 / side as f32, (i / (side + 1)) as f32 / side as f32);
        large.positions.push(vec3(x * 4.0 - 2.0, (x * 20.0).sin() * 0.05, z * 4.0 - 2.0));
    }
    for i in 0..side * side {
        let a = i + i / side;
        large.faces.push(Face { verts: vec![a, a + side + 1, a + side + 2, a + 1], slot: 0 });
    }
    let triangles = large.triangle_count();
    add(&mut ui, Vec3::ZERO, Vec3::ONE, Shape::Mesh(large.into()));
    add(&mut ui, vec3(0.0, 0.1, 0.0), Vec3::splat(0.5), Shape::Box(Default::default()));
    frame_all(&mut ui);
    for (name, points, edges, faces) in
        [("grid only", false, false, false), ("points", true, false, false), ("all", true, true, true)]
    {
        snap_to(&mut ui, points, edges, faces);
        let from = at(&ui, vec3(0.0, 0.35, 0.25));
        ui.hover_at(from);
        ui.run();
        ui.drag_at(from);
        ui.step();
        let mut times = Vec::new();
        for i in 1..=30 {
            ui.hover_at(from + vec2(5.0 * i as f32, 2.0 * i as f32));
            let start = Instant::now();
            ui.step();
            times.push(start.elapsed().as_secs_f32() * 1000.0);
        }
        ui.drop_at(from);
        ui.run();
        act(&mut ui, Action::Undo);
        times.sort_by(f32::total_cmp);
        eprintln!("{triangles} triangles, {name}: median {:.1} ms, longest {:.1} ms", times[15], times[29]);
    }
}
