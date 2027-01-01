//! Putting copies along a line with the mouse.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec3, vec3};
use polyonga::actions::Action;
use polyonga::along::{AlongAction, AlongTool};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::shape::BoxShape;
use polyonga_core::{Along, Evaluator, Lang, Object, ObjectId, Transform};

/// A fence next to an empty place, which is selected.
fn yard() -> (Ui, ObjectId) {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let shared = ui.state().shared.clone();
    let part = ui.state().editor.library.find("building/fence").unwrap().clone();
    let mut session = shared.lock();
    let fence = session
        .edit(|doc| {
            let id = doc.add_part(&part, Vec3::ZERO, Lang::Tr)?;
            doc.set_transform(id, Transform::at(vec3(-9.0, 0.0, 6.0)))?;
            Ok(id)
        })
        .unwrap();
    session.selection = vec![fence];
    let editor = &mut ui.state_mut().editor;
    editor.frame(&session);
    editor.camera.target = Vec3::ZERO;
    editor.camera.distance = 26.0;
    drop(session);
    ui.run();
    (ui, fence)
}

fn copies(ui: &Ui, fence: ObjectId) -> usize {
    ui.state().shared.lock().doc().linked_with(fence).len().saturating_sub(1)
}

fn click_ground(ui: &mut Ui, x: f32, z: f32) {
    let pos = at(ui, vec3(x, 0.0, z));
    click_at(ui, pos);
}

#[test]
fn clicks_draw_a_fence() {
    let (mut ui, fence) = yard();
    let count = object_count(&ui);
    ui.key_press(Key::P);
    ui.run();
    ui.get_by_label("\u{15e}imdi \u{e7}izginin ba\u{15f}lad\u{131}\u{11f}\u{131} yere t\u{131}kla");
    click_ground(&mut ui, -6.0, 3.0);
    assert_eq!((copies(&ui, fence), object_count(&ui)), (0, count), "one place is no line yet");
    click_ground(&mut ui, 0.0, 3.0);
    let straight = copies(&ui, fence);
    assert!(straight >= 3, "{straight}");
    click_ground(&mut ui, 5.0, -2.0);
    click_ground(&mut ui, 0.0, -6.0);
    let all = copies(&ui, fence);
    assert!(all > straight + 4, "{all}");
    let far = at(&ui, vec3(-6.0, 0.0, -4.0));
    ui.hover_at(far);
    ui.run();
    shot(&mut ui, "along_fence");

    // Backspace takes the last place back, and Ctrl+Z the last change, not the whole line.
    ui.key_press(Key::Backspace);
    ui.run();
    ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    ui.run();
    assert_eq!(copies(&ui, fence), all);
    for _ in 0..2 {
        ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        ui.run();
    }
    assert_eq!(copies(&ui, fence), straight);
    assert_eq!(ui.state().editor.along.as_ref().unwrap().points.len(), 2);

    ui.state_mut().editor.along.as_mut().unwrap().how.spacing *= 2.0;
    click(&mut ui, "90\u{b0} \u{e7}evir (R)");
    assert!(copies(&ui, fence) < straight);
    ui.key_press(Key::Enter);
    ui.run();
    assert!(ui.state().editor.along.is_none());
    let shared = ui.state().shared.clone();
    let group = shared.lock().selection.clone();
    assert!(shared.lock().doc().get(group[0]).unwrap().is_group());
    act(&mut ui, Action::Undo);
    assert_eq!(object_count(&ui), count, "all of it is one step");
}

#[test]
fn taking_all_clicks_back_and_cancel_leave_nothing() {
    let (mut ui, fence) = yard();
    let count = object_count(&ui);
    act(&mut ui, Action::Along(polyonga::along::AlongAction::Toggle));
    click_ground(&mut ui, -4.0, 0.0);
    click_ground(&mut ui, 4.0, 0.0);
    assert!(copies(&ui, fence) > 0);
    for _ in 0..3 {
        ui.key_press(Key::Delete);
        ui.run();
    }
    assert_eq!(object_count(&ui), count, "Delete takes clicks back and spares the fence");
    assert!(ui.state().editor.along.is_some());
    click_ground(&mut ui, -4.0, 0.0);
    click_ground(&mut ui, 4.0, 0.0);
    click(&mut ui, "Vazge\u{e7}");
    assert!(ui.state().editor.along.is_none());
    assert_eq!((object_count(&ui), copies(&ui, fence)), (count, 0));
}

#[test]
fn the_right_button_offers_the_new_tools() {
    let (mut ui, fence) = yard();
    // The middle of one of its pieces, because a fence has gaps.
    let shared = ui.state().shared.clone();
    ui.state_mut().editor.frame(&shared.lock());
    ui.run();
    let doc = shared.lock().doc().clone();
    let piece = doc.subtree(fence).into_iter().find(|&id| !doc.get(id).unwrap().is_group()).unwrap();
    let bounds = ui.state_mut().editor.evaluator.bounds(&doc, &[piece]);
    let pos = at(&ui, bounds.center());
    ui.hover_at(pos);
    ui.run();
    for pressed in [true, false] {
        let modifiers = Modifiers::NONE;
        ui.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers });
    }
    ui.run();
    shot(&mut ui, "copy_menu");
    ui.get_by_label_contains("Kopyay\u{131} tekrarla");
    let entries = ui.get_all_by_label_contains("\u{c7}izgi boyunca diz").count();
    assert!(entries >= 2, "in the menu and in the panel: {entries}");
}

#[test]
fn redo_finishes_the_tool_and_a_moved_source_is_measured_again() {
    let (mut ui, fence) = yard();
    let shared = ui.state().shared.clone();
    act(&mut ui, Action::Along(polyonga::along::AlongAction::Toggle));
    // Something else moves the fence before the first copies.
    shared.lock().edit(|doc| doc.set_transform(fence, Transform::at(vec3(-9.0, 0.0, -9.0)))).unwrap();
    ui.run();
    assert!(ui.state().editor.along.is_some());
    click_ground(&mut ui, -4.0, 0.0);
    click_ground(&mut ui, 4.0, 0.0);
    let made = copies(&ui, fence);
    assert_eq!(made, 4);
    let group = shared.lock().doc().objects().iter().map(|o| o.id).max().unwrap();
    let doc = shared.lock().doc().clone();
    let group = doc.root_of(group);
    let bounds = ui.state_mut().editor.evaluator.bounds(&doc, &[group]);
    assert!(bounds.center().z.abs() < 0.2 && bounds.center().x.abs() < 0.3, "on the line: {bounds:?}");

    act(&mut ui, Action::Undo);
    assert_eq!(copies(&ui, fence), 0);
    act(&mut ui, Action::Redo);
    assert_eq!(copies(&ui, fence), made);
    assert!(ui.state().editor.along.is_some(), "the last click came back");
    click(&mut ui, "Vazge\u{e7}");
    assert_eq!(copies(&ui, fence), 0);
    act(&mut ui, Action::Redo);
    assert_eq!(copies(&ui, fence), made);
    assert!(ui.state().editor.along.is_none(), "the row came back as a finished one");
}

#[test]
fn distances_are_typed_and_long_things_fit() {
    let mut ui = open();
    let shared = ui.state().shared.clone();
    let shape = Shape::Box(BoxShape { size: vec3(30.0, 1.0, 1.0) });
    let bridge = shared.lock().edit(|doc| doc.add(Object::new("bridge", Some(shape)))).unwrap();
    shared.lock().selection = vec![bridge];
    act(&mut ui, Action::Along(polyonga::along::AlongAction::Toggle));
    ui.run();
    assert_eq!(ui.state().editor.along.as_ref().unwrap().how.spacing, 30.0);

    let i18n = ui.state().editor.i18n();
    let tool = ui.state_mut().editor.along.as_mut().unwrap();
    tool.points = vec![Vec3::ZERO, vec3(60.0, 0.0, 0.0)];
    tool.make(&mut shared.lock(), i18n).unwrap();
    ui.run();
    assert_eq!(copies(&ui, bridge), 2);
    // Its first letter alone would ask for far too many copies.
    ui.get_by_role_and_label(Role::SpinButton, "Distance (m)").click();
    ui.run();
    for c in ["0", ".", "5"] {
        ui.event(Event::Text(c.into()));
        ui.run();
    }
    ui.key_press(Key::Enter);
    ui.run();
    let tool = ui.state().editor.along.as_ref().expect("Enter only ends the typing");
    assert_eq!(tool.how.spacing, 0.5);
    assert_eq!(copies(&ui, bridge), 120);
}

/// A finished straight fence from one place to another, which is selected.
fn finished(ui: &mut Ui) -> ObjectId {
    ui.key_press(Key::P);
    ui.run();
    click_ground(ui, -6.0, 3.0);
    click_ground(ui, 2.0, 3.0);
    ui.key_press(Key::Enter);
    ui.run();
    ui.state().shared.lock().selection[0]
}

fn drag_ground(ui: &mut Ui, from: [f32; 2], to: [f32; 2]) {
    let (from, to) = (at(ui, vec3(from[0], 0.0, from[1])), at(ui, vec3(to[0], 0.0, to[1])));
    drag(ui, from, to);
}

#[test]
fn a_finished_line_can_be_pulled_into_another_shape() {
    let (mut ui, fence) = yard();
    let group = finished(&mut ui);
    let straight = copies(&ui, fence);
    let shared = ui.state().shared.clone();
    let before = shared.lock().doc().clone();
    click(&mut ui, "\u{c7}izgiyi d\u{fc}zenle");
    let places = |ui: &Ui| ui.state().editor.along.as_ref().unwrap().points.clone();
    assert!(ui.state().editor.along.as_ref().unwrap().is_old_row());
    assert_eq!(places(&ui).len(), 2);
    assert_eq!(*shared.lock().doc(), before, "looking changes nothing");

    // The end, then the small point in the middle, which becomes a place.
    drag_ground(&mut ui, [2.0, 3.0], [6.0, 3.0]);
    assert!(places(&ui)[1].distance(vec3(6.0, 0.0, 3.0)) < 0.6, "{:?}", places(&ui));
    assert!(copies(&ui, fence) > straight);
    let end = places(&ui)[1];
    drag_ground(&mut ui, [(end.x - 6.0) * 0.5, 3.0], [0.0, -5.0]);
    assert_eq!(places(&ui).len(), 3);
    assert!(places(&ui)[1].distance(vec3(0.0, 0.0, -5.0)) < 0.6, "{:?}", places(&ui));
    assert_eq!(ui.state().shared.lock().selection, [group], "the same row");
    let long = copies(&ui, fence);
    shot(&mut ui, "along_edit");

    // A click beside the line adds nothing until that is asked for.
    click_ground(&mut ui, 6.0, -5.0);
    assert_eq!(places(&ui).len(), 3);
    click(&mut ui, "T\u{131}klad\u{131}k\u{e7}a uzat");
    click_ground(&mut ui, 6.0, -5.0);
    assert_eq!(places(&ui).len(), 4);
    act(&mut ui, Action::Undo);
    assert_eq!((places(&ui).len(), copies(&ui, fence)), (3, long));

    // Delete takes the place under the pointer.
    let middle = at(&ui, places(&ui)[1]);
    ui.hover_at(middle);
    ui.run();
    ui.key_press(Key::Delete);
    ui.run();
    assert_eq!(places(&ui), [places(&ui)[0], end]);
    let beside = at(&ui, vec3(0.0, 0.0, 8.0));
    ui.hover_at(beside);
    ui.run();
    ui.key_press(Key::Delete);
    ui.run();
    assert_eq!(places(&ui).len(), 2, "a row keeps two places");

    ui.key_press(Key::Enter);
    ui.run();
    assert!(ui.state().editor.along.is_none());
    act(&mut ui, Action::Undo);
    assert_eq!(*shared.lock().doc(), before, "all of it is one step");
}

#[test]
fn cancel_gives_the_old_line_back_and_scaled_rows_follow_the_pointer() {
    let (mut ui, fence) = yard();
    let group = finished(&mut ui);
    let shared = ui.state().shared.clone();
    let mut wide = shared.lock().doc().get(group).unwrap().transform;
    wide.scale = Vec3::splat(1.5);
    wide.rotation = vec3(0.0, 35.0, 0.0);
    shared.lock().edit(|doc| doc.set_transform(group, wide)).unwrap();
    ui.run();
    let before = shared.lock().doc().clone();

    // A copy inside of the row leads to it as well.
    let inside = before.children(Some(group)).next().unwrap().id;
    shared.lock().selection = vec![inside];
    act(&mut ui, Action::Along(polyonga::along::AlongAction::Edit));
    let end = ui.state().editor.along.as_ref().unwrap().points[1];
    let goal = vec3(1.0, 0.0, 6.0);
    let (from, to) = (at(&ui, end), at(&ui, goal));
    drag(&mut ui, from, to);
    let tool = ui.state().editor.along.as_ref().unwrap();
    assert!(tool.points[1].distance(goal) < 0.6, "{:?}", tool.points);
    assert!((tool.scale() - 1.5).abs() < 1e-3);
    let (length, count) = tool.sums();
    assert!((length - tool.points[0].distance(tool.points[1])).abs() < 0.01, "real meters: {length}");
    assert_eq!(copies(&ui, fence), count);
    click(&mut ui, "Vazge\u{e7}");
    assert!(ui.state().editor.along.is_none());
    assert_eq!(*shared.lock().doc(), before);

    // P with the row selected changes it, too.
    shared.lock().selection = vec![group];
    ui.key_press(Key::P);
    ui.run();
    assert!(ui.state().editor.along.as_ref().unwrap().is_old_row());
    ui.key_press(Key::Escape);
    ui.run();
    assert!(ui.state().editor.along.is_none());
    assert!(*shared.lock().doc() == before);
}

/// A finished row of small boxes, which is selected.
fn row(size: Vec3, spacing: f32, line: &[Vec3]) -> (Ui, ObjectId) {
    let mut ui = open();
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut piece = Object::new("piece", Some(Shape::Box(BoxShape { size })));
    piece.transform = Transform::at(vec3(0.0, 0.0, 30.0));
    let piece = session.edit(|doc| doc.add(piece)).unwrap();
    let unit = Evaluator::default().unit(session.doc(), &[piece]).unwrap();
    let how = Along { spacing, turns: true, is_round: false, quarters: 0 };
    let group = session.edit(|doc| doc.along(&unit, line, &how, "row")).unwrap();
    session.selection = vec![group];
    let camera = &mut ui.state_mut().editor.camera;
    (camera.target, camera.distance) = (Vec3::ZERO, 26.0);
    drop(session);
    ui.run();
    (ui, group)
}

fn tool(ui: &Ui) -> &AlongTool {
    ui.state().editor.along.as_ref().unwrap()
}

fn undo(ui: &mut Ui) {
    ui.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    ui.run();
}

fn type_distance(ui: &mut Ui, text: &str) {
    ui.get_by_role_and_label(Role::SpinButton, "Distance (m)").click();
    ui.run();
    ui.event(Event::Text(text.into()));
    ui.run();
    ui.key_press(Key::Enter);
    ui.run();
}

#[test]
fn looking_at_a_row_with_an_unusual_distance_changes_nothing() {
    for (spacing, scale) in [(0.2, 0.2), (50.0, 1.0)] {
        let (mut ui, group) = row(Vec3::splat(0.1), spacing, &[Vec3::ZERO, Vec3::X * spacing * 3.0]);
        let shared = ui.state().shared.clone();
        let place = Transform { scale: Vec3::splat(scale), ..shared.lock().doc().get(group).unwrap().transform };
        shared.lock().edit(|doc| doc.set_transform(group, place)).unwrap();
        ui.run();
        let revision = shared.lock().revision();
        act(&mut ui, Action::Along(AlongAction::Edit));
        ui.run();
        assert_eq!((shared.lock().revision(), tool(&ui).how.spacing), (revision, spacing));
        assert!((tool(&ui).spacing() - spacing * scale).abs() < 1e-5);
        type_distance(&mut ui, "1");
        assert!((tool(&ui).spacing() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn undo_takes_settings_back_as_well() {
    let (mut ui, fence) = yard();
    ui.state_mut().editor.settings.lang = Lang::En;
    act(&mut ui, Action::Along(AlongAction::Toggle));
    for (x, z) in [(-6.0, 3.0), (0.0, 3.0), (5.0, -2.0)] {
        click_ground(&mut ui, x, z);
    }
    let (points, how, count) = (tool(&ui).points.clone(), tool(&ui).how, copies(&ui, fence));
    ui.key_press(Key::R);
    ui.run();
    click(&mut ui, "Curves instead of corners");
    assert_eq!((tool(&ui).how.quarters, tool(&ui).how.is_round), (1, false));
    undo(&mut ui);
    assert_eq!((tool(&ui).how.quarters, tool(&ui).how.is_round), (1, true));
    undo(&mut ui);
    assert_eq!((&tool(&ui).points, tool(&ui).how, copies(&ui, fence)), (&points, how, count));

    // Moving the slider is one step, however many distances it goes through.
    for to in [0.7, 0.9] {
        let slider = ui.get_by_role_and_label(Role::Slider, "Distance (m)").rect();
        let at = |x: f32| slider.left_center() + vec2(slider.width() * x, 0.0);
        drag(&mut ui, at(0.4), at(to));
    }
    let wide = tool(&ui).how.spacing;
    assert!(wide > how.spacing && copies(&ui, fence) < count, "{wide}");
    undo(&mut ui);
    let middle = tool(&ui).how.spacing;
    assert!(middle > how.spacing && middle < wide, "{middle}");
    undo(&mut ui);
    assert_eq!((&tool(&ui).points, tool(&ui).how, copies(&ui, fence)), (&points, how, count));
    undo(&mut ui);
    assert_eq!(tool(&ui).points, points[..2]);
}

#[test]
fn a_line_without_copies_can_be_drawn_again() {
    let (mut ui, fence) = yard();
    act(&mut ui, Action::Along(AlongAction::Toggle));
    click_ground(&mut ui, -4.0, 0.0);
    click_ground(&mut ui, 4.0, 0.0);
    let count = copies(&ui, fence);
    click(&mut ui, "T\u{131}klad\u{131}k\u{e7}a uzat");
    assert!(!tool(&ui).adds);
    click(&mut ui, "Son noktay\u{131} sil");
    assert_eq!((copies(&ui, fence), tool(&ui).points.len()), (0, 1));
    click_ground(&mut ui, 4.0, 0.0);
    assert_eq!(copies(&ui, fence), count);
}

#[test]
fn a_line_that_goes_all_around_stays_closed() {
    let corners = [vec3(-4.0, 0.0, -4.0), vec3(4.0, 0.0, -4.0), vec3(4.0, 0.0, 4.0), vec3(-4.0, 0.0, 4.0)];
    let (mut ui, _) = row(vec3(0.2, 1.0, 0.2), 1.0, &[&corners[..], &corners[..1]].concat());
    act(&mut ui, Action::Along(AlongAction::Edit));
    assert_eq!(tool(&ui).sums().1, 32);
    drag_ground(&mut ui, [-4.0, -4.0], [-6.0, -5.0]);
    let points = tool(&ui).points.clone();
    assert!(points[0].distance(vec3(-6.0, 0.0, -5.0)) < 0.6 && points[0] == points[4], "{points:?}");
    undo(&mut ui);
    assert!(tool(&ui).points[0].distance(corners[0]) < 1e-3 && tool(&ui).points[4].distance(corners[0]) < 1e-3);

    // Without that corner, and then without another one, when only one side is left.
    for (corner, left) in [(corners[0], 4), (corners[2], 2)] {
        let pos = at(&ui, corner);
        ui.hover_at(pos);
        ui.run();
        ui.key_press(Key::Delete);
        ui.run();
        let points = &tool(&ui).points;
        assert_eq!((points.len(), points[0] == points[left - 1]), (left, left == 4), "{points:?}");
    }
    undo(&mut ui);
    assert_eq!(tool(&ui).points.len(), 4);
}

#[test]
fn backspace_opens_a_line_that_was_just_closed() {
    let (mut ui, _) = yard();
    act(&mut ui, Action::Along(AlongAction::Toggle));
    for (x, z) in [(-4.0, 3.0), (4.0, 3.0), (0.0, -4.0)] {
        click_ground(&mut ui, x, z);
    }
    let open = tool(&ui).points.clone();
    click_ground(&mut ui, -4.0, 3.0);
    assert_eq!((tool(&ui).points.len(), tool(&ui).points[3]), (4, open[0]));
    ui.key_press(Key::Backspace);
    ui.run();
    assert_eq!(tool(&ui).points, open);
}

#[test]
fn stretched_rows_show_real_meters() {
    let (mut ui, group) = row(vec3(0.2, 1.0, 0.2), 1.0, &[vec3(-4.0, 0.0, 0.0), vec3(4.0, 0.0, 0.0)]);
    let shared = ui.state().shared.clone();
    let wide = Transform { scale: vec3(2.0, 1.0, 1.0), ..shared.lock().doc().get(group).unwrap().transform };
    shared.lock().edit(|doc| doc.set_transform(group, wide)).unwrap();
    act(&mut ui, Action::Along(AlongAction::Edit));
    let (length, count) = tool(&ui).sums();
    assert!((length - 16.0).abs() < 1e-3 && count == 9, "{length} {count}");
    assert!((tool(&ui).spacing() - 2.0).abs() < 1e-5);
    type_distance(&mut ui, "4");
    let doc = shared.lock().doc().clone();
    let places: Vec<f32> = doc.children(Some(group)).map(|o| doc.world_matrix(o.id).w_axis.x).collect();
    assert_eq!(places.len(), 5);
    assert!(places.windows(2).all(|p| (p[1] - p[0] - 4.0).abs() < 1e-3), "{places:?}");
}

#[test]
fn a_drag_that_changes_nothing_leaves_earlier_steps_alone() {
    let (mut ui, group) = row(vec3(0.2, 1.0, 0.2), 1.0, &[vec3(-4.0, 0.0, 0.0), vec3(4.0, 0.0, 0.0)]);
    let shared = ui.state().shared.clone();
    shared.lock().edit(|doc| doc.add(Object::new("other", Some(Shape::Box(BoxShape::default()))))).unwrap();
    shared.lock().selection = vec![group];
    ui.state_mut().editor.camera.pitch = 0.2;
    act(&mut ui, Action::Along(AlongAction::Edit));
    let before = shared.lock().doc().clone();
    let revision = shared.lock().revision();
    let (middle, sky) = (at(&ui, Vec3::ZERO), in_view(&ui, 0.5, 0.02));
    ui.hover_at(middle);
    ui.run();
    ui.drag_at(middle);
    ui.step();
    ui.hover_at(sky);
    ui.step();
    assert!(tool(&ui).is_held() && tool(&ui).pointed.is_none(), "the small point is held over the sky");
    ui.drop_at(sky);
    ui.run();
    assert_eq!((tool(&ui).points.len(), tool(&ui).can_undo()), (2, false));
    // The same settings again are no change either.
    let i18n = ui.state().editor.i18n();
    ui.state_mut().editor.along.as_mut().unwrap().make(&mut shared.lock(), i18n).unwrap();
    assert_eq!(shared.lock().revision(), revision);
    click(&mut ui, "Cancel");
    assert_eq!(shared.lock().revision(), revision);
    assert_eq!(*shared.lock().doc(), before);
}

#[test]
fn every_side_of_a_closed_line_gets_places() {
    let corners = [vec3(-4.0, 0.0, -4.0), vec3(4.0, 0.0, -4.0), vec3(4.0, 0.0, 4.0), vec3(-4.0, 0.0, 4.0)];
    let (mut ui, _) = row(vec3(0.2, 1.0, 0.2), 1.0, &[&corners[..], &corners[..1]].concat());
    act(&mut ui, Action::Along(AlongAction::Edit));
    drag_ground(&mut ui, [-4.0, 0.0], [-7.0, 0.0]);
    let points = tool(&ui).points.clone();
    assert_eq!(points.len(), 6);
    assert!(points[0].distance(corners[0]) < 1e-3 && points[5].distance(corners[0]) < 1e-3, "{points:?}");
    assert!(points[4].distance(vec3(-7.0, 0.0, 0.0)) < 0.6, "{points:?}");
}

#[test]
fn what_was_taken_back_comes_again() {
    let (mut ui, group) = row(vec3(0.2, 1.0, 0.2), 1.0, &[vec3(-4.0, 0.0, 0.0), vec3(4.0, 0.0, 0.0)]);
    let shared = ui.state().shared.clone();
    shared.lock().edit(|doc| doc.add(Object::new("other", Some(Shape::Box(BoxShape::default()))))).unwrap();
    shared.lock().selection = vec![group];
    act(&mut ui, Action::Along(AlongAction::Edit));
    let before = shared.lock().doc().clone();
    let revision = shared.lock().revision();
    ui.key_press(Key::R);
    ui.run();
    drag_ground(&mut ui, [4.0, 0.0], [6.0, 2.0]);
    let (points, wanted) = (tool(&ui).points.clone(), shared.lock().doc().clone());

    // Back to the beginning there is nothing left to undo, and the project is as it was.
    undo(&mut ui);
    undo(&mut ui);
    assert!(!tool(&ui).can_undo() && *shared.lock().doc() == before);
    assert_eq!(shared.lock().revision(), revision);
    for _ in 0..2 {
        ui.key_press_modifiers(Modifiers::COMMAND, Key::Y);
        ui.run();
    }
    assert_eq!((&tool(&ui).points, tool(&ui).how.quarters, tool(&ui).can_redo()), (&points, 1, false));
    assert!(*shared.lock().doc() == wanted);

    // A click on a place that moves nothing keeps what can come back, but a change does not.
    undo(&mut ui);
    let end = at(&ui, tool(&ui).points[1]);
    click_at(&mut ui, end);
    assert!(tool(&ui).can_redo());
    ui.key_press(Key::R);
    ui.run();
    assert!(!tool(&ui).can_redo());
    for _ in 0..3 {
        ui.key_press(Key::R);
        ui.run();
    }
    undo(&mut ui);
    undo(&mut ui);
    undo(&mut ui);
    undo(&mut ui);
    undo(&mut ui);
    assert_eq!(shared.lock().revision(), revision);
    ui.key_press(Key::Enter);
    ui.run();
    undo(&mut ui);
    assert_eq!(shared.lock().doc().objects().len(), before.objects().len() - 1, "the step before the line");
}

#[test]
fn undoing_beyond_a_new_line_loses_nothing() {
    let (mut ui, fence) = yard();
    let shared = ui.state().shared.clone();
    let place = Transform::at(vec3(-9.0, 0.0, 8.0));
    shared.lock().edit(|doc| doc.set_transform(fence, place)).unwrap();
    act(&mut ui, Action::Along(AlongAction::Toggle));
    click_ground(&mut ui, -4.0, 0.0);
    click_ground(&mut ui, 4.0, 0.0);
    let wanted = shared.lock().doc().clone();
    for _ in 0..3 {
        undo(&mut ui);
    }
    assert_ne!(shared.lock().doc().get(fence).unwrap().transform, place);
    for _ in 0..3 {
        ui.key_press_modifiers(Modifiers::COMMAND, Key::Y);
        ui.run();
    }
    assert!(*shared.lock().doc() == wanted);
}
