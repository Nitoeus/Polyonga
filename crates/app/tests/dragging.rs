//! Dragging things in the 3D view: how smooth it is and where they end up.

mod common;

use common::*;
use eframe::egui::{Key, Pos2, vec2};
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::mesh_edit::Element;
use polyonga_core::geometry::{Face, Mesh, MeshOp, Shape};
use std::time::Instant;

/// Box whose sides consist of `side` x `side` squares, with shared corners.
fn grid_box(side: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut known = std::collections::HashMap::new();
    let mut vertex = |mesh: &mut Mesh, p: [u32; 3]| {
        *known.entry(p).or_insert_with(|| {
            mesh.positions.push(Vec3::from(p.map(|c| c as f32 / side as f32)) - Vec3::new(0.5, 0.0, 0.5));
            mesh.positions.len() as u32 - 1
        })
    };
    for axis in 0..3 {
        for (level, is_far) in [(0, false), (side, true)] {
            for i in 0..side {
                for j in 0..side {
                    let corner = |u: u32, v: u32| {
                        let mut p = [level; 3];
                        (p[(axis + 1) % 3], p[(axis + 2) % 3]) = (u, v);
                        p
                    };
                    let mut verts = vec![corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)];
                    if !is_far {
                        verts.reverse();
                    }
                    let verts = verts.into_iter().map(|p| vertex(&mut mesh, p)).collect::<Vec<_>>();
                    mesh.faces.push(Face { verts, slot: 0 });
                }
            }
        }
    }
    mesh
}

fn top_faces(mesh: &Mesh) -> Vec<usize> {
    (0..mesh.faces.len()).filter(|&f| mesh.face_normal(f).y > 0.9 && mesh.face_center(f).y > 0.99).collect()
}

/// Moves the pointer in small steps while the button is down and prints how long a picture takes.
fn time_drag(ui: &mut Ui, name: &str, from: Pos2) {
    ui.hover_at(from);
    ui.step();
    ui.drag_at(from);
    ui.step();
    let mut times: Vec<f32> = Vec::new();
    for i in 1..=60 {
        ui.hover_at(from - vec2(0.0, i as f32 * 2.0));
        let start = Instant::now();
        ui.step();
        times.push(start.elapsed().as_secs_f32() * 1000.0);
        ui.render().expect("rendering works");
    }
    ui.drop_at(from - vec2(0.0, 120.0));
    ui.run();
    times.sort_by(f32::total_cmp);
    eprintln!("  {name}: median {:.1} ms, 95 % {:.1} ms, longest {:.1} ms", times[30], times[56], times[59]);
}

#[test]
fn one_arrow_at_a_time() {
    let mut ui = open();
    edit(&mut ui, Shape::Box(Default::default()), vec![], Element::Face);
    let top = top_faces(&mesh(&ui));
    act(&mut ui, Action::Mesh(MeshOp::ExtrudeFaces { faces: top, distance: 0.25 }));
    let height = |ui: &Ui| mesh(ui).positions.iter().map(|p| p.y).fold(0.0, f32::max);
    let end = at(&ui, Vec3::new(0.0, 1.25, 0.0));
    shot(&mut ui, "amount_arrow");
    // There is no room above, so the arrow stands inside of the box and still pulls upwards.
    drag(&mut ui, end + vec2(0.0, 40.0), end + vec2(0.0, 20.0));
    assert!(height(&ui) > 1.26, "{}", height(&ui));
    act(&mut ui, Action::Undo);
    let top = top_faces(&mesh(&ui));
    ui.state_mut().editor.camera.distance *= 2.0;
    act(&mut ui, Action::Mesh(MeshOp::ExtrudeFaces { faces: top, distance: 0.25 }));
    let end = at(&ui, Vec3::new(0.0, 1.25, 0.0));
    // The whole arrow can be dragged, and it changes the last step.
    drag(&mut ui, end - vec2(0.0, 40.0), end - vec2(0.0, 90.0));
    let taller = height(&ui);
    assert!(taller > 1.3 && mesh(&ui).faces.len() == 10, "{taller}");
    assert!((taller * 100.0).fract().abs() < 1e-2 || (taller * 100.0).fract() > 0.99, "whole centimeters: {taller}");
    let has_amount = |ui: &Ui| ui.state().editor.mesh_edit.as_ref().unwrap().adjust.is_some();
    assert!(has_amount(&ui));

    // The tool brings its own arrows back, which move in steps finer than the grid.
    ui.key_press(Key::W);
    ui.run();
    assert!(!has_amount(&ui));
    let end = at(&ui, Vec3::new(0.0, taller, 0.0));
    drag(&mut ui, end - vec2(0.0, 60.0), end - vec2(0.0, 80.0));
    let moved = height(&ui) - taller;
    assert!(moved > 0.01 && moved < 0.25, "{moved}");
    assert!(
        ((moved / 0.05).round() * 0.05 - moved).abs() < 1e-3 || ((moved / 0.01).round() * 0.01 - moved).abs() < 1e-3
    );
    act(&mut ui, Action::Undo);
    assert_eq!(height(&ui), taller, "the whole drag is one step");
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn extruding_and_moving_are_quick() {
    for side in [1, 30, 90] {
        let mut ui = start_on_card(vec2(1920.0, 1080.0));
        let large = grid_box(side);
        eprintln!("{} faces", large.faces.len());
        edit(&mut ui, Shape::Mesh(large.into()), vec![], Element::Face);
        let faces = top_faces(&mesh(&ui));
        ui.state_mut().editor.mesh_edit.as_mut().unwrap().faces = faces.iter().copied().collect();
        act(&mut ui, Action::Mesh(MeshOp::ExtrudeFaces { faces, distance: 0.1 }));
        let top = at(&ui, Vec3::new(0.0, 1.1, 0.0));
        time_drag(&mut ui, "changing the amount", top - vec2(0.0, 50.0));
        // Choosing the tool brings its arrows back.
        act(&mut ui, Action::SetTool(Tool::Move));
        let top = ui.state().editor.mesh_edit.as_ref().unwrap().center(ui.state().shared.lock().doc()).unwrap();
        let arrow = at(&ui, top) - vec2(0.0, 70.0);
        time_drag(&mut ui, "moving with the arrow", arrow);
    }
}
