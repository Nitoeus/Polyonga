//! Brushes, even surfaces and the settings of soft shapes.

mod common;

use common::*;
use eframe::egui::{Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::sculpt::Sculpt;
use polyonga_core::geometry::check::check;
use polyonga_core::geometry::{Axis, BooleanOp, Brush, Modifier, Shape};
use polyonga_core::{Lang, Object, ObjectModifier};

fn shape(kind: &str) -> Shape {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap()
}

fn add(ui: &mut Ui, object: Object) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let id = session.edit(|doc| doc.add(object)).unwrap();
    session.selection = vec![id];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
}

fn sculpt(ui: &Ui) -> &Sculpt {
    ui.state().editor.sculpt.as_ref().expect("sculpting")
}

/// Starts to sculpt a ball with an even surface.
fn ball(lang: Lang, dark: bool) -> Ui {
    let mut ui = start(vec2(1360.0, 840.0), lang, dark);
    let mut object = Object::new("ball", Some(shape("sphere")));
    object.smooth = 50.0;
    add(&mut ui, object);
    act(&mut ui, Action::ToggleSculpt);
    act(&mut ui, Action::Remesh);
    ui
}

#[test]
fn every_stroke_is_one_step() {
    let mut ui = ball(Lang::Tr, true);
    let before = mesh(&ui);
    let revision = ui.state().shared.lock().revision();
    let (from, to) = (in_view(&ui, 0.46, 0.45), in_view(&ui, 0.52, 0.5));
    drag(&mut ui, from, to);
    let first = mesh(&ui);
    assert_ne!(first, before);
    assert!(first.volume() > before.volume() && check(&first).is_clean());
    drag(&mut ui, to, from);
    let second = mesh(&ui);
    assert_ne!(second, first);
    act(&mut ui, Action::Undo);
    assert_eq!(mesh(&ui), first);
    act(&mut ui, Action::Undo);
    assert_eq!(mesh(&ui), before);
    assert_eq!(ui.state().shared.lock().revision(), revision);
    assert_eq!(sculpt(&ui).triangles(), before.triangle_count(), "sculpting goes on after undo");
    act(&mut ui, Action::Redo);
    assert_eq!(mesh(&ui), first);
}

#[test]
fn the_picture_shows_the_stroke() {
    let mut ui = ball(Lang::En, true);
    let from = in_view(&ui, 0.5, 0.5);
    drag(&mut ui, from, from + vec2(40.0, 20.0));
    ui.hover_at(in_view(&ui, 0.1, 0.9));
    ui.run();
    // The message would disappear between the two pictures on a busy computer.
    ui.state_mut().editor.toasts = Default::default();
    ui.run();
    let patched = ui.render().unwrap();
    shot(&mut ui, "stroke_patched");
    // Everything is sent to the graphics card again after leaving and coming back.
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Redo);
    let fresh = ui.render().unwrap();
    shot(&mut ui, "stroke_fresh");
    let far = |a: &[u8], b: &[u8]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 6);
    let different = patched.as_raw().chunks(4).zip(fresh.as_raw().chunks(4)).filter(|(a, b)| far(a, b)).count();
    assert!(different < 60, "{different} pixels");
}

#[test]
fn both_sides_and_all_brushes() {
    let mut ui = ball(Lang::Tr, true);
    act(&mut ui, Action::Symmetry(Some(Axis::X)));
    for brush in Brush::ALL {
        act(&mut ui, Action::SetBrush(brush));
        let before = mesh(&ui);
        let from = at(&ui, Vec3::new(0.2, 0.6, 0.45));
        drag(&mut ui, from, from + vec2(30.0, -25.0));
        // The graphics card may be slow in tests, so it has to catch up.
        ui.render().unwrap();
        let after = mesh(&ui);
        assert_ne!(after, before, "{brush:?}");
        assert!(check(&after).is_clean(), "{brush:?}");
        let bounds = after.bounds();
        assert!((bounds.min.x + bounds.max.x).abs() < 0.01, "{brush:?} {bounds:?}");
    }
    let place = at(&ui, Vec3::new(0.2, 0.6, 0.45));
    ui.hover_at(place);
    ui.run();
    shot(&mut ui, "sculpt");
}

#[test]
fn a_box_needs_an_even_surface() {
    let mut ui = start(vec2(1360.0, 1100.0), Lang::En, false);
    let mut object = Object::new("box", Some(shape("box")));
    object.modifiers = vec![ObjectModifier::Geometry(Modifier::Taper { amount: 0.5 })];
    add(&mut ui, object);
    click(&mut ui, "Sculpt");
    assert!(sculpt(&ui).is_coarse());
    ui.get_by_label("The faces are too large for this brush. Make the surface even first.");
    shot(&mut ui, "sculpt_coarse");
    let guess = sculpt(&ui).estimate() as f32;
    click(&mut ui, "Make the surface even");
    let count = sculpt(&ui).triangles() as f32;
    assert!((guess / count - 1.0).abs() < 0.1, "{guess} {count}");
    assert!(!sculpt(&ui).is_coarse());
    click(&mut ui, "Grab");
    assert_eq!(sculpt(&ui).brush, Brush::Grab);
    click(&mut ui, "Done");
    assert!(ui.state().editor.sculpt.is_none());
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Undo);
    let session = ui.state().shared.lock();
    assert_eq!(session.doc().objects()[0].modifiers.len(), 1, "the shape has its settings again");
}

#[test]
fn other_modes_end_sculpting() {
    let mut ui = ball(Lang::En, true);
    let modes: [fn() -> Action; 4] =
        [|| Action::Deselect, || Action::SetTool(Tool::Move), || Action::ToggleMeshEdit, || Action::Delete];
    for mode in modes {
        if ui.state().editor.sculpt.is_none() {
            act(&mut ui, Action::SetBrush(Brush::Smooth));
        }
        assert!(ui.state().editor.mesh_edit.is_none());
        act(&mut ui, mode());
        assert!(ui.state().editor.sculpt.is_none());
    }
    assert_eq!(object_count(&ui), 0);
}

#[test]
fn an_unfinished_stroke_can_be_given_up() {
    let mut ui = ball(Lang::En, true);
    let (before, count) = (mesh(&ui), ui.state().shared.lock().revision());
    ui.hover_at(in_view(&ui, 0.1, 0.9));
    ui.run();
    // Messages go away by themselves, on a slow computer between the two pictures.
    ui.state_mut().editor.toasts = Default::default();
    ui.run();
    let clean = ui.render().unwrap();
    let from = in_view(&ui, 0.5, 0.5);
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    ui.hover_at(from + vec2(30.0, 0.0));
    ui.step();
    ui.state_mut().editor.sculpt = None;
    ui.step();
    ui.drop_at(from + vec2(30.0, 0.0));
    ui.run();
    assert_eq!((mesh(&ui), ui.state().shared.lock().revision()), (before, count));
    act(&mut ui, Action::ToggleSculpt);
    ui.hover_at(in_view(&ui, 0.1, 0.9));
    ui.state_mut().editor.toasts = Default::default();
    ui.run();
    let again = ui.render().unwrap();
    let far = |a: &[u8], b: &[u8]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 6);
    let different = clean.as_raw().chunks(4).zip(again.as_raw().chunks(4)).filter(|(a, b)| far(a, b)).count();
    assert!(different < 60, "{different} pixels");
}

#[test]
fn soft_shapes_have_their_settings() {
    let mut ui = start(vec2(1360.0, 1000.0), Lang::Tr, true);
    let mut top = Object::new("top", Some(shape("sphere")));
    top.transform.position = Vec3::new(0.0, 0.9, 0.0);
    add(&mut ui, top);
    add(&mut ui, Object::new("base", Some(shape("box"))));
    {
        let shared = ui.state().shared.clone();
        let mut session = shared.lock();
        let ids: Vec<_> = session.doc().objects().iter().map(|o| o.id).collect();
        session
            .edit(|doc| {
                doc.boolean(ids[1], ids[0], BooleanOp::Union)?;
                doc.soften(ids[1], ids[0], 0.3, 0.0)?;
                let decimate = Modifier::Decimate { ratio: 0.5, keep_colors: true };
                doc.get_mut(ids[1])?.modifiers.push(ObjectModifier::Geometry(decimate));
                Ok(())
            })
            .unwrap();
        session.selection = vec![ids[1]];
        ui.state_mut().editor.frame(&session);
    }
    ui.run();
    ui.get_by_role_and_label(Role::SpinButton, "Geçiş (m)");
    ui.get_by_role_and_label(Role::SpinButton, "Kalan %");
    ui.get_by_label_contains("→");
    shot(&mut ui, "blend");
}

#[test]
fn the_brushes_fit_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    add(&mut ui, Object::new("ball", Some(shape("sphere"))));
    act(&mut ui, Action::ToggleSculpt);
    act(&mut ui, Action::Remesh);
    shot(&mut ui, "small_sculpt");
    let tool = ui.get_by_role_and_label(Role::Button, "Tut çek").rect();
    let done = ui.get_by_role_and_label(Role::Button, "Bitti").rect();
    assert!(tool.right() < done.left() || tool.bottom() < done.top(), "{tool} {done}");
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn strokes_on_a_large_mesh_are_quick() {
    use std::time::Instant;
    let mut ui = open();
    let mut object = Object::new("ball", Some(shape("sphere")));
    object.smooth = 50.0;
    add(&mut ui, object);
    act(&mut ui, Action::ToggleSculpt);
    ui.state_mut().editor.sculpt.as_mut().unwrap().detail = 0.0068;
    act(&mut ui, Action::Remesh);
    let triangles = sculpt(&ui).triangles();
    let ms = |start: Instant| start.elapsed().as_secs_f32() * 1000.0;
    for brush in Brush::ALL {
        act(&mut ui, Action::SetBrush(brush));
        let from = in_view(&ui, 0.45, 0.45);
        ui.hover_at(from);
        ui.run();
        ui.drag_at(from);
        ui.step();
        let mut times = Vec::new();
        for i in 1..=30 {
            ui.hover_at(from + vec2(4.0 * i as f32, 2.0 * i as f32));
            let start = Instant::now();
            ui.step();
            times.push(ms(start));
        }
        let start = Instant::now();
        ui.drop_at(from + vec2(120.0, 60.0));
        ui.step();
        let end = ms(start);
        ui.run();
        times.sort_by(f32::total_cmp);
        eprintln!(
            "{triangles} triangles, {brush:?}: median {:.1} ms, longest {:.1} ms, release {end:.0} ms",
            times[15], times[29]
        );
    }
}
