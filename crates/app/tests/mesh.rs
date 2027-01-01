//! Editing points, edges and faces with the mouse.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, Role, TouchPhase, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::commands::Command;
use polyonga::mesh_edit::{Element, Picked};
use polyonga_core::Lang;
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::{Axis, Face, Mesh, MeshOp, Modifier, Shape};

fn assert_closed(mesh: &Mesh) {
    let report = check(mesh);
    assert!(report.is_clean(), "{report:?}");
}

fn ball(ui: &Ui) -> Pos2 {
    let grip = ui.state().editor.mesh_edit.as_ref().unwrap().adjust.as_ref().unwrap().grip.unwrap();
    let (from, to) = (at(ui, grip.base + grip.step * 0.1), at(ui, grip.base + grip.step * 0.101));
    from + (to - from).normalized() * 46.0
}

#[test]
fn rounds_an_edge_with_the_ball() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Edge);
    let near = at(&ui, Vec3::new(0.5, 0.5, 0.5));
    click_at(&mut ui, near);
    assert_eq!(ui.state().editor.mesh_edit.as_ref().unwrap().edges.len(), 1);
    click(&mut ui, "Bevel edges");
    assert_eq!(mesh(&ui).faces.len(), 7);
    let before = mesh(&ui).volume();
    let from = ball(&ui);
    ui.hover_at(from);
    ui.run();
    let distance = ui.state().editor.camera.distance;
    for _ in 0..3 {
        let modifiers = Modifiers::NONE;
        let (unit, phase) = (MouseWheelUnit::Line, TouchPhase::Move);
        ui.event(Event::MouseWheel { unit, delta: vec2(0.0, 1.0), phase, modifiers, source: MouseWheelSource::Wheel });
        ui.run();
    }
    assert_eq!(mesh(&ui).faces.len(), 10, "the wheel adds rounds");
    assert_eq!(ui.state().editor.camera.distance, distance, "and does not zoom");
    let away = from + (from - near).normalized() * 40.0;
    drag(&mut ui, from, away);
    assert!(mesh(&ui).volume() < before, "a wider edge takes more away");
    assert_closed(&mesh(&ui));
    shot(&mut ui, "edit_edge");
    // Everything since the click on the button is one step.
    ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    ui.run();
    assert_eq!(mesh(&ui).faces.len(), 6);
}

#[test]
fn cuts_with_the_knife() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Edge);
    ui.key_press(Key::K);
    ui.run();
    // Across two sides of the box, over the edge between them.
    let (left, right) = (at(&ui, Vec3::new(-0.5, 0.5, 0.5)), at(&ui, Vec3::new(0.5, 0.6, -0.5)));
    click_at(&mut ui, left);
    click_at(&mut ui, right);
    let wrong = in_view(&ui, 0.5, 0.45);
    click_at(&mut ui, wrong);
    ui.key_press(Key::Delete);
    ui.run();
    shot(&mut ui, "edit_knife");
    let knife = |ui: &Ui| ui.state().editor.mesh_edit.as_ref().unwrap().knife.as_ref().map(|k| k.points.len());
    assert_eq!(knife(&ui), Some(3), "two ends and the edge between them");
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!(knife(&ui), None);
    assert_eq!(mesh(&ui).faces.len(), 8);
    assert_closed(&mesh(&ui));
    // Escape only gives up the next cut.
    ui.key_press(Key::K);
    ui.run();
    click_at(&mut ui, left);
    ui.key_press(Key::Escape);
    ui.run();
    assert!(knife(&ui).is_none() && ui.state().editor.mesh_edit.is_some());
    assert_eq!(mesh(&ui).faces.len(), 8);
}

#[test]
fn modifiers_follow_the_edit() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let mirror = Modifier::Mirror { axis: Axis::X, offset: 0.8 };
    edit(&mut ui, Shape::Box(Default::default()), vec![mirror], Element::Face);
    // The box moves to the right, where the mirror puts the original.
    let front = at(&ui, Vec3::new(0.8, 0.5, 0.5));
    click_at(&mut ui, front);
    assert_eq!(ui.state().editor.mesh_edit.as_ref().unwrap().faces.len(), 1);
    ui.key_press(Key::X);
    ui.run();
    assert_eq!(mesh(&ui).faces.len(), 10);
    let bounds = |ui: &mut Ui| {
        let shared = ui.state().shared.clone();
        let session = shared.lock();
        ui.state_mut().editor.model_bounds(&session)
    };
    let both = bounds(&mut ui);
    assert!((both.max.z - 0.75).abs() < 1e-4 && (both.min.x + 1.3).abs() < 1e-4, "{both:?}");
    shot(&mut ui, "edit_mirror");
    click(&mut ui, "Bitti");
    shot(&mut ui, "edited_shape");
    click(&mut ui, "Şekle geri dön");
    let object = ui.state().shared.lock().doc().objects()[0].clone();
    assert!(matches!(object.shape, Some(Shape::Box(_))) && object.modifiers.len() == 1 && object.source.is_none());
    reach(&mut ui, "Hepsini uygula");
    assert_eq!(mesh(&ui).faces.len(), 12);
    assert!(ui.state().shared.lock().doc().objects()[0].modifiers.is_empty());
}

#[test]
fn soft_selection_takes_neighbors_along() {
    let mut ui = open();
    edit(&mut ui, Shape::Sphere(Default::default()), vec![], Element::Vertex);
    let start = mesh(&ui);
    let up = (0..start.positions.len()).max_by(|&a, &b| start.positions[a].y.total_cmp(&start.positions[b].y)).unwrap();
    ui.state_mut().editor.mesh_edit.as_mut().unwrap().pick(Some(Picked::Vertex(up as u32)), false);
    let soft = ui.get_by_label("Soft selection");
    soft.scroll_to_me();
    ui.run();
    click(&mut ui, "Soft selection");
    ui.get_by_role_and_label(Role::SpinButton, "Radius");
    shot(&mut ui, "edit_soft");
    act(&mut ui, Action::Nudge(Vec3::Y));
    let moved = mesh(&ui);
    let lifted: Vec<f32> = start.positions.iter().zip(&moved.positions).map(|(a, b)| b.y - a.y).collect();
    assert!((lifted[up] - 0.25).abs() < 1e-5);
    assert!(lifted.iter().any(|d| (0.01..0.24).contains(d)) && lifted.contains(&0.0));
}

#[test]
fn every_tool_works_from_the_panel() {
    let mut ui = open();
    edit(&mut ui, Shape::Cylinder(Default::default()), vec![], Element::Edge);
    click(&mut ui, "More tools");
    let rim = |ui: &Ui| {
        let mesh = mesh(ui);
        let high = |v: u32| mesh.positions[v as usize].y > 0.99;
        polyonga_core::geometry::topology::unique_edges(&mesh).into_iter().find(|&(a, b)| high(a) && high(b)).unwrap()
    };
    let pick = |ui: &mut Ui, picked: Picked, extend: bool| {
        ui.state_mut().editor.mesh_edit.as_mut().unwrap().pick(Some(picked), extend);
        ui.run();
    };
    let edge = rim(&ui);
    pick(&mut ui, Picked::Edge(edge), false);
    reach(&mut ui, "Select loop");
    assert_eq!(ui.state().editor.mesh_edit.as_ref().unwrap().edges.len(), 12);
    reach(&mut ui, "Keep sharp");
    assert_eq!(mesh(&ui).sharp.len(), 12);
    reach(&mut ui, "Keep sharp");
    assert!(mesh(&ui).sharp.is_empty());
    reach(&mut ui, "Bevel edges");
    assert!(mesh(&ui).faces.len() > 14);
    assert_closed(&mesh(&ui));

    act(&mut ui, Action::SetElement(Element::Face));
    for name in ["Bridge", "Inset together", "Flip side"] {
        assert!(ui.query_by_role_and_label(Role::Button, name).is_some(), "{name}");
    }
    let top = (0..mesh(&ui).faces.len()).find(|&f| mesh(&ui).face_normal(f).y > 0.99).unwrap();
    let bottom = (0..mesh(&ui).faces.len()).find(|&f| mesh(&ui).face_normal(f).y < -0.99).unwrap();
    pick(&mut ui, Picked::Face(top), false);
    pick(&mut ui, Picked::Face(bottom), true);
    act(&mut ui, Action::Mesh(MeshOp::InsetFaces { faces: vec![top, bottom], amount: 0.5, together: false }));
    reach(&mut ui, "Bridge");
    assert_closed(&mesh(&ui));
    shot(&mut ui, "edit_bridge");

    // A hole can be extended and closed again.
    let side = (0..mesh(&ui).faces.len()).max_by_key(|&f| mesh(&ui).face_center(f).z.to_bits()).unwrap();
    act(&mut ui, Action::Mesh(MeshOp::DeleteFaces { faces: vec![side] }));
    act(&mut ui, Action::SetElement(Element::Edge));
    for edge in check(&mesh(&ui)).open_edges {
        pick(&mut ui, Picked::Edge((edge.0.min(edge.1), edge.0.max(edge.1))), true);
    }
    reach(&mut ui, "Extrude");
    reach(&mut ui, "Fill hole");
    assert!(check(&mesh(&ui)).open_edges.is_empty());

    // Commands say what they need.
    act(&mut ui, Action::Deselect);
    let session = ui.state().shared.lock();
    for (id, need) in [("mesh.bridge", "need.pair"), ("mesh.sharp", "need.edges"), ("mesh.knife_cut", "need.cut")] {
        assert_eq!(Command::get(id).needs.missing(&ui.state().editor, &session), Some(need));
    }
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn selecting_in_a_large_mesh_is_quick() {
    use std::time::Instant;
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Edge);
    // A wavy sheet with 317 x 317 squares.
    let side = 317;
    let mut large = Mesh::default();
    for i in 0..(side + 1) * (side + 1) {
        let (x, z) = ((i % (side + 1)) as f32 / side as f32, (i / (side + 1)) as f32 / side as f32);
        large.positions.push(Vec3::new(x - 0.5, (x * 20.0).sin() * 0.05 + 0.5, z - 0.5));
    }
    for i in 0..side * side {
        let a = i + i / side;
        large.faces.push(Face { verts: vec![a, a + side + 1, a + side + 2, a + 1], slot: 0 });
    }
    let shared = ui.state().shared.clone();
    let id = shared.lock().doc().objects()[0].id;
    let triangles = large.triangle_count();
    shared
        .lock()
        .edit(|doc| {
            doc.get_mut(id)?.shape = Some(Shape::Mesh(large.into()));
            Ok(())
        })
        .unwrap();
    ui.run();
    for element in [Element::Vertex, Element::Edge, Element::Face] {
        act(&mut ui, Action::SetElement(element));
        let mut times: Vec<f32> = Vec::new();
        for i in 0..20 {
            let pos = in_view(&ui, 0.4 + 0.005 * i as f32, 0.5);
            ui.hover_at(pos);
            ui.step();
            ui.drag_at(pos);
            ui.step();
            ui.drop_at(pos);
            let start = Instant::now();
            ui.step();
            times.push(start.elapsed().as_secs_f32() * 1000.0);
        }
        times.sort_by(f32::total_cmp);
        eprintln!("{triangles} triangles, {element:?}: median {:.1} ms, longest {:.1} ms", times[10], times[19]);
    }
}
