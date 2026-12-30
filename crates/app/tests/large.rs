//! Scenes with a million triangles.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, pos2, vec2};
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::LeftTab;
use polyonga_core::Object;
use polyonga_core::geometry::{Face, Mesh, Shape};
use std::f32::consts::{PI, TAU};
use std::time::Instant;

/// Dented ball of quads, so that no two faces are alike.
fn ball(columns: u32, rows: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for row in 0..=rows {
        for column in 0..columns {
            let (up, around) = (PI * (row as f32 + 0.5) / (rows as f32 + 1.0), TAU * column as f32 / columns as f32);
            let radius = 1.0 + 0.05 * (around * 9.0).sin() * (up * 7.0).sin();
            mesh.positions.push(radius * Vec3::new(up.sin() * around.cos(), up.cos(), up.sin() * around.sin()));
        }
    }
    let at = |row: u32, column: u32| row * columns + column % columns;
    for row in 0..rows {
        for column in 0..columns {
            let verts = vec![at(row, column), at(row, column + 1), at(row + 1, column + 1), at(row + 1, column)];
            mesh.faces.push(Face { verts, slot: 0 });
        }
    }
    mesh
}

/// Objects in rows; returns the number of triangles.
fn fill(ui: &mut Ui, objects: u32, columns: u32, rows: u32) -> usize {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let side = (objects as f32).sqrt().ceil() as u32;
    let mesh = ball(columns, rows);
    session
        .edit(|doc| {
            for i in 0..objects {
                let mut object = Object::new("ball", Some(Shape::Mesh(mesh.clone().into())));
                object.transform.position = Vec3::new((i % side) as f32 * 2.5, 1.0, (i / side) as f32 * 2.5);
                doc.add(object)?;
            }
            Ok(())
        })
        .unwrap();
    ui.state_mut().editor.frame(&session);
    mesh.triangle_count() * objects as usize
}

fn time(ui: &mut Ui, name: &str, count: usize, mut step: impl FnMut(&mut Ui, usize)) -> f32 {
    let (mut times, mut drawn): (Vec<f32>, Vec<f32>) = (0..count)
        .map(|i| {
            let start = Instant::now();
            step(ui, i);
            let time = start.elapsed().as_secs_f32() * 1000.0;
            // The next step begins with a graphics card that has nothing left to do.
            ui.render().expect("rendering works");
            (time, start.elapsed().as_secs_f32() * 1000.0 - time)
        })
        .unzip();
    for list in [&mut times, &mut drawn] {
        list.sort_by(f32::total_cmp);
    }
    let (middle, last) = (count / 2, count - 1);
    eprintln!(
        "  {name}: {:.1} ms, slowest {:.1} ms; graphics card with reading back {:.1} ms, slowest {:.1} ms",
        times[middle], times[last], drawn[middle], drawn[last]
    );
    times[middle]
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn a_million_triangles_are_usable() {
    for (objects, columns, rows) in [(5, 400, 250), (1000, 25, 20), (4000, 14, 9)] {
        let mut ui = start_on_card(vec2(1920.0, 1080.0));
        let triangles = fill(&mut ui, objects, columns, rows);
        eprintln!("{objects} objects with {triangles} triangles");
        time(&mut ui, "first picture", 1, |ui, _| ui.step());
        ui.run();
        let step = |ui: &mut Ui, _| ui.step();
        time(&mut ui, "nothing happens", 30, step);
        time(&mut ui, "turning the view", 30, |ui, _| {
            ui.state_mut().editor.camera.yaw += 0.02;
            ui.step();
        });
        time(&mut ui, "first look under the pointer", 1, |ui, _| {
            ui.hover_at(in_view(ui, 0.5, 0.5));
            ui.step();
        });
        time(&mut ui, "moving the pointer", 30, |ui, i| {
            ui.hover_at(in_view(ui, 0.4 + i as f32 * 0.005, 0.5));
            ui.step();
        });
        ui.hover_at(pos2(2.0, 2.0));
        let shared = ui.state().shared.clone();
        let id = shared.lock().doc().objects()[0].id;
        shared.lock().selection = vec![id];
        ui.step();
        time(&mut ui, "turning the view with one selected", 30, |ui, _| {
            ui.state_mut().editor.camera.yaw += 0.02;
            ui.step();
        });
        time(&mut ui, "moving one object", 30, |ui, _| {
            let mut session = shared.lock();
            session.set_gesture(true);
            session.edit(|doc| doc.get_mut(id).map(|o| o.transform.position.x += 0.01)).unwrap();
            drop(session);
            ui.step();
        });
        time(&mut ui, "undo", 1, |ui, _| {
            ui.key_press_modifiers(Modifiers::CTRL, Key::Z);
            ui.step();
        });
        time(&mut ui, "selecting everything", 1, |ui, _| {
            ui.state_mut().editor.act(Action::SelectAll);
            ui.step();
            ui.step();
        });
        time(&mut ui, "turning the view with all selected", 10, |ui, _| {
            ui.state_mut().editor.camera.yaw += 0.02;
            ui.step();
        });
        time(&mut ui, "moving all objects", 10, |ui, _| {
            let mut session = shared.lock();
            let ids = session.selection.clone();
            session.set_gesture(true);
            let edit = |doc: &mut polyonga_core::Document| {
                ids.iter().try_for_each(|&id| doc.get_mut(id).map(|o| o.transform.rotation.y += 0.5))
            };
            session.edit(edit).unwrap();
            drop(session);
            ui.step();
        });
        shared.lock().set_gesture(false);
        ui.state_mut().editor.left_tab = LeftTab::Scene;
        time(&mut ui, "list of all objects", 10, step);
        shot(&mut ui, &format!("large_{objects}"));
    }
}
