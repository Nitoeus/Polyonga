//! Painting pictures on models.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Role, vec2};
use egui_kittest::kittest::Queryable;
use polyonga::actions::Action;
use polyonga::editor::Tool;
use polyonga::painting::Painting;
use polyonga::workspace::Workspace;
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::geometry::{Axis, Modifier, Shape};
use polyonga_core::image::Image;
use polyonga_core::palette::Rgb;
use polyonga_core::{Lang, Object, ObjectModifier, Pattern};
use std::time::Instant;

const RED: Rgb = Rgb([200, 40, 40]);

fn shape(kind: &str) -> Shape {
    Shape::all().into_iter().find(|s| s.kind() == kind).unwrap()
}

/// Adds a shape and starts to paint it.
fn paint(ui: &mut Ui, kind: &str) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut object = Object::new("thing", Some(shape(kind)));
    object.smooth = 50.0;
    let id = session.edit(|doc| doc.add(object)).unwrap();
    session.selection = vec![id];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
    act(ui, Action::TogglePainting);
    painting(ui).color = RED;
    ui.run();
}

fn painting(ui: &mut Ui) -> &mut Painting {
    ui.state_mut().editor.painting.as_mut().expect("painting")
}

/// The picture on the first object.
fn picture(ui: &Ui) -> Image {
    let session = ui.state().shared.lock();
    let texture = session.doc().objects()[0].texture.expect("a texture");
    let Pattern::Image(id) = texture.pattern else { panic!("{texture:?}") };
    session.doc().image(id).unwrap().image.clone()
}

fn painted(image: &Image) -> usize {
    image.pixels().iter().filter(|p| p[3] > 0).count()
}

fn click_with(ui: &mut Ui, pos: Pos2, modifiers: Modifiers) {
    ui.hover_at(pos);
    ui.run();
    ui.event(Event::ModifiersChanged(modifiers));
    let event = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers };
    ui.event(event(true));
    ui.step();
    ui.event(event(false));
    ui.step();
    ui.event(Event::ModifiersChanged(Modifiers::NONE));
    ui.run();
}

#[test]
fn every_stroke_is_one_step() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    paint(&mut ui, "sphere");
    assert!(picture(&ui).is_clear());
    let (from, to) = (in_view(&ui, 0.4, 0.4), in_view(&ui, 0.6, 0.55));
    drag(&mut ui, from, to);
    let first = picture(&ui);
    assert!(painted(&first) > 500, "{}", painted(&first));
    let (from, to) = (in_view(&ui, 0.6, 0.4), in_view(&ui, 0.4, 0.55));
    drag(&mut ui, from, to);
    let second = picture(&ui);
    assert!(painted(&second) > painted(&first));
    shot(&mut ui, "painting");
    act(&mut ui, Action::Undo);
    assert_eq!(picture(&ui), first);
    act(&mut ui, Action::Undo);
    assert!(picture(&ui).is_clear());
    act(&mut ui, Action::Redo);
    act(&mut ui, Action::Redo);
    assert_eq!(picture(&ui), second);
    assert!(ui.state().editor.painting.is_some(), "painting goes on after undo");
    for _ in 0..3 {
        act(&mut ui, Action::Undo);
    }
    assert!(ui.state().editor.painting.is_none(), "there is no picture any more");
}

#[test]
fn both_views_show_the_stroke() {
    let mut ui = open();
    paint(&mut ui, "sphere");
    assert!(ui.query_by_label("UV view").is_none(), "the flat surface is only shown when asked for");
    let whole = ui.get_by_label("3D view").rect();
    click(&mut ui, "Model + UV");
    assert!(ui.get_by_label("UV view").rect().width() < whole.width());
    painting(&mut ui).strength = 0.7;
    let from = in_view(&ui, 0.45, 0.45);
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    ui.hover_at(from + vec2(60.0, 40.0));
    ui.step();
    shot(&mut ui, "paint_held");
    ui.drop_at(from + vec2(60.0, 40.0));
    ui.run();
    ui.hover_at(in_view(&ui, 0.02, 0.97));
    ui.run();
    ui.state_mut().editor.toasts = Default::default();
    ui.run();
    let patched = ui.render().unwrap();
    shot(&mut ui, "paint_patched");
    // Everything is sent to the graphics card again after leaving and coming back.
    act(&mut ui, Action::Undo);
    act(&mut ui, Action::Redo);
    let fresh = ui.render().unwrap();
    let far = |a: &[u8], b: &[u8]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 4);
    let different = patched.as_raw().chunks(4).zip(fresh.as_raw().chunks(4)).filter(|(a, b)| far(a, b)).count();
    assert!(different < 40, "{different} pixels");

    // A stroke that is lost halfway leaves nothing behind.
    act(&mut ui, Action::Undo);
    ui.hover_at(in_view(&ui, 0.02, 0.97));
    ui.run();
    let clean = ui.render().unwrap();
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    ui.hover_at(from + vec2(60.0, 40.0));
    ui.step();
    ui.state_mut().editor.painting = None;
    ui.drop_at(from);
    ui.run();
    act(&mut ui, Action::TogglePainting);
    click(&mut ui, "Model + UV");
    painting(&mut ui).color = RED;
    ui.hover_at(in_view(&ui, 0.02, 0.97));
    ui.run();
    ui.state_mut().editor.toasts = Default::default();
    ui.run();
    painting(&mut ui).strength = 0.7;
    ui.run();
    let after = ui.render().unwrap();
    let different = clean.as_raw().chunks(4).zip(after.as_raw().chunks(4)).filter(|(a, b)| far(a, b)).count();
    assert!(different < 40, "{different} pixels");
}

#[test]
fn tools_do_what_they_say() {
    let mut ui = open();
    paint(&mut ui, "box");
    let middle = in_view(&ui, 0.5, 0.5);
    click(&mut ui, "Fill");
    assert_eq!(painting(&mut ui).tool, PaintTool::Fill);
    click_at(&mut ui, middle);
    let one = painted(&picture(&ui));
    click_with(&mut ui, middle, Modifiers::SHIFT);
    let all = painted(&picture(&ui));
    assert!(all > one * 5 && one > 1000, "{one} {all}");
    shot(&mut ui, "paint_filled");

    // Alt takes the color that is there and does not turn the view.
    let camera = ui.state().editor.camera;
    painting(&mut ui).color = Rgb([1, 2, 3]);
    click_with(&mut ui, middle, Modifiers::ALT);
    assert_eq!(painting(&mut ui).color, RED);
    assert!(ui.state().editor.camera == camera);
    assert_eq!(painted(&picture(&ui)), all);

    click(&mut ui, "Erase");
    click_at(&mut ui, middle);
    let erased = painted(&picture(&ui));
    assert!(erased < all, "{erased}");
    click_with(&mut ui, middle, Modifiers::ALT);
    let own = {
        let session = ui.state().shared.lock();
        let doc = session.doc();
        doc.palette.get(doc.objects()[0].swatch(0)).color
    };
    assert_eq!(painting(&mut ui).color, own, "the color of the shape where nothing is painted");

    // A color of the palette becomes the color of the brush, and the object keeps its own.
    click(&mut ui, "blue");
    let session = ui.state().shared.lock().doc().clone();
    let blue = session.palette.get(session.palette.find("blue").unwrap()).color;
    assert_eq!(painting(&mut ui).color, blue);
    assert_eq!(session.palette.get(session.objects()[0].swatch(0)).color, own);

    click(&mut ui, "Smooth");
    let before = picture(&ui);
    drag(&mut ui, middle, middle + vec2(20.0, 0.0));
    assert_ne!(picture(&ui), before);
    act(&mut ui, Action::Symmetry(Some(Axis::X)));
    shot(&mut ui, "paint_tools");
    click(&mut ui, "Done");
    assert!(ui.state().editor.painting.is_none());
    ui.get_by_role_and_label(Role::Button, "Paint with a brush");
}

#[test]
fn a_click_chooses_what_is_painted() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let ids = {
        let mut session = shared.lock();
        let ids = session.edit(|doc| {
            let mut add = |x: f32| {
                let mut object = Object::new("box", Some(shape("box")));
                object.transform.position.x = x;
                doc.add(object)
            };
            let ids = [add(-1.0)?, add(1.0)?];
            doc.group(&ids, "pair", glam::Vec3::ZERO)?;
            Ok(ids)
        });
        session.selection.clear();
        ui.state_mut().editor.frame(&session);
        ids.unwrap()
    };
    act(&mut ui, Action::Enter(Workspace::Color));
    shot(&mut ui, "color_page");
    click(&mut ui, "Fırçayla boya");
    ui.get_by_label("Şimdi boyayacağın parçaya tıkla.");
    assert_eq!(ui.state().editor.tool, Tool::Canvas);
    shot(&mut ui, "color_choose");
    act(&mut ui, Action::Deselect);
    assert_eq!(ui.state().editor.tool, Tool::Select);
    click(&mut ui, "Fırçayla boya");
    let place = at(&ui, glam::vec3(1.0, 0.5, 0.5));
    click_at(&mut ui, place);
    assert_eq!(shared.lock().selection, [ids[1]], "one part of the group");
    assert_eq!(painting(&mut ui).id, ids[1]);
}

#[test]
fn the_panel_explains_and_remembers() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    paint(&mut ui, "sphere");
    let middle = in_view(&ui, 0.5, 0.5);
    drag(&mut ui, middle, middle + vec2(60.0, 0.0));
    painting(&mut ui).color = Rgb([20, 90, 200]);
    drag(&mut ui, middle + vec2(0.0, 60.0), middle + vec2(60.0, 60.0));
    assert_eq!(ui.state().editor.used_colors, [Rgb([20, 90, 200]), RED]);
    shot(&mut ui, "paint_panel");
    reach(&mut ui, &RED.hex());
    assert_eq!(painting(&mut ui).color, RED);

    let before = painting(&mut ui).radius;
    ui.key_press(Key::CloseBracket);
    ui.run();
    let larger = painting(&mut ui).radius;
    assert!((larger / before - 1.2).abs() < 1e-3, "{before} {larger}");
    for _ in 0..60 {
        ui.key_press(Key::OpenBracket);
        ui.step();
    }
    let sizes = painting(&mut ui).sizes();
    assert_eq!(painting(&mut ui).radius, *sizes.start());
    ui.get_by_role_and_label(Role::SpinButton, "Boyut (m)");
    click(&mut ui, "Sil");
    shot(&mut ui, "paint_erase");
    act(&mut ui, Action::TogglePainting);
    ui.key_press(Key::CloseBracket);
    ui.run();
    assert!(ui.state().editor.painting.is_none());
}

#[test]
fn changed_faces_keep_their_paint() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, false);
    paint(&mut ui, "box");
    let (from, to) = (in_view(&ui, 0.4, 0.5), in_view(&ui, 0.6, 0.45));
    drag(&mut ui, from, to);
    let original = picture(&ui);
    act(&mut ui, Action::TogglePainting);
    let modify = |ui: &mut Ui, modifiers: Vec<ObjectModifier>| {
        let shared = ui.state().shared.clone();
        let mut session = shared.lock();
        let id = session.doc().objects()[0].id;
        session.set_gesture(false);
        session
            .edit(|doc| {
                doc.get_mut(id)?.modifiers = modifiers;
                Ok(())
            })
            .unwrap();
        drop(session);
        ui.run();
    };
    let bevel = Modifier::all().into_iter().find(|m| m.kind() == "bevel").unwrap();
    modify(&mut ui, vec![ObjectModifier::Geometry(bevel)]);
    ui.get_by_label_contains("boya en yakın yerlere taşındı");
    shot(&mut ui, "paint_carried");
    let cover = |ui: &mut Ui| {
        let shared = ui.state().shared.clone();
        let session = shared.lock();
        let scene = ui.state_mut().editor.scene(&session);
        scene[0].cover.clone().unwrap()
    };
    assert!(cover(&mut ui).is_carried && painted(&cover(&mut ui).picture.image) > 500);
    modify(&mut ui, Vec::new());
    assert!(!cover(&mut ui).is_carried);
    assert_eq!(cover(&mut ui).picture.image, original);
}

#[test]
fn other_modes_end_painting() {
    let mut ui = open();
    paint(&mut ui, "box");
    let end: [Action; 6] = [
        Action::Deselect,
        Action::ToggleSculpt,
        Action::ToggleMeshEdit,
        Action::SetTool(Tool::Paint),
        Action::Enter(Workspace::Model),
        Action::Delete,
    ];
    for action in end {
        if ui.state().editor.painting.is_none() {
            act(&mut ui, Action::TogglePainting);
        }
        assert!(ui.state().editor.painting.is_some());
        assert!(ui.state().editor.sculpt.is_none() && ui.state().editor.mesh_edit.is_none());
        act(&mut ui, action);
        assert!(ui.state().editor.painting.is_none());
    }
    ui.key_press(Key::Escape);
    ui.run();
}

#[test]
fn painting_fits_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    paint(&mut ui, "sphere");
    let (from, to) = (in_view(&ui, 0.45, 0.45), in_view(&ui, 0.55, 0.5));
    drag(&mut ui, from, to);
    shot(&mut ui, "small_painting");
    let done = ui.get_by_role_and_label(Role::Button, "Bitti").rect();
    assert!(done.right() < 800.0 && done.bottom() < 540.0);
    for name in ["Fırça", "Doldur", "Yumuşat", "Sil"] {
        let card = ui.get_by_role_and_label(Role::Button, name).rect();
        assert!(card.top() > done.bottom() && card.right() < 800.0 && card.bottom() < 540.0, "{name} {card}");
    }
}

#[test]
#[ignore = "measures time; run it alone in a release build"]
fn painting_is_quick() {
    let mut ui = open();
    paint(&mut ui, "sphere");
    let ms = |start: Instant| start.elapsed().as_secs_f32() * 1000.0;
    let rounds = [(0.05, false), (0.2, false), (1.0, false), (0.05, true), (0.2, true), (1.0, true)];
    for (round, (radius, is_split)) in rounds.into_iter().enumerate() {
        ui.state_mut().editor.uv.is_split = is_split;
        ui.run();
        let brush = painting(&mut ui);
        // Another color each time, so that there is something to change.
        (brush.radius, brush.color, brush.strength) = (radius, Rgb([40 * round as u8, 90, 200]), 0.6);
        ui.run();
        let from = in_view(&ui, 0.42, 0.5);
        ui.hover_at(from);
        ui.run();
        let before = picture(&ui);
        ui.drag_at(from);
        ui.step();
        let mut frames = Vec::new();
        for i in 1..=15 {
            // Tests draw without a graphics card, which would take time from the next step.
            ui.render().unwrap();
            ui.hover_at(from + vec2(i as f32 * 6.0, (i % 5) as f32));
            let start = Instant::now();
            ui.step();
            frames.push(ms(start));
        }
        ui.drop_at(from + vec2(90.0, 0.0));
        let start = Instant::now();
        ui.step();
        let end = ms(start);
        ui.run();
        let after = picture(&ui);
        let changed = before.pixels().iter().zip(after.pixels()).filter(|(a, b)| a != b).count();
        assert!(changed > 1000, "{changed}");
        frames.sort_by(f32::total_cmp);
        let (frame, longest) = (frames[frames.len() / 2], frames[frames.len() - 1]);
        eprintln!(
            "{radius} m, UV {is_split}, {changed} pixels: {frame:.1} ms, longest {longest:.1} ms, end {end:.1} ms"
        );
    }
}
