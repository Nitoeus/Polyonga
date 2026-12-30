//! The list of all objects.

mod common;

use common::*;
use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, pos2, vec2};
use egui_kittest::kittest::Queryable;
use polyonga::editor::LeftTab;
use polyonga_core::{Object, ObjectId};

/// Three hundred objects, of which the second is a group with one more inside.
fn long_list() -> Ui {
    let mut ui = open();
    let shared = ui.state().shared.clone();
    let add = |doc: &mut polyonga_core::Document| {
        for i in 1..=300 {
            doc.add(Object::new(format!("Object {i}"), None))?;
        }
        let mut inner = Object::new("Inside", None);
        inner.parent = Some(ObjectId(2));
        doc.add(inner)
    };
    shared.lock().edit(add).unwrap();
    ui.state_mut().editor.left_tab = LeftTab::Scene;
    ui.run();
    ui
}

fn scroll(ui: &mut Ui, amount: f32) {
    ui.hover_at(pos2(230.0, 400.0));
    let (unit, delta, modifiers) = (MouseWheelUnit::Point, vec2(0.0, amount), Modifiers::NONE);
    let (phase, source) = (TouchPhase::Move, MouseWheelSource::Wheel);
    ui.event(Event::MouseWheel { unit, delta, phase, modifiers, source });
    ui.run();
}

#[test]
fn a_long_list_shows_the_lines_in_sight() {
    let mut ui = long_list();
    ui.get_by_label("Object 1");
    assert!(ui.query_by_label("Object 200").is_none(), "lines out of sight are not made");
    shot(&mut ui, "outliner_top");
    scroll(&mut ui, -100_000.0);
    assert!(ui.query_by_label("Object 1").is_none());
    click(&mut ui, "Object 300");
    assert_eq!(ui.state().shared.lock().selection, [ObjectId(300)]);
    shot(&mut ui, "outliner_end");
}

#[test]
fn renaming_goes_on_after_scrolling() {
    let mut ui = long_list();
    let at = ui.get_by_label("Object 3").rect().center();
    double_click_at(&mut ui, at);
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    ui.event(Event::Text("Tower".into()));
    ui.run();
    scroll(&mut ui, -28.0);
    ui.event(Event::Text("s".into()));
    ui.run();
    ui.key_press(Key::Enter);
    ui.run();
    assert_eq!(ui.state().shared.lock().doc().get(ObjectId(3)).unwrap().name, "Towers");
}

#[test]
fn something_selected_elsewhere_opens_its_group() {
    let mut ui = long_list();
    assert!(ui.query_by_label("Inside").is_none());
    ui.state().shared.lock().selection = vec![ObjectId(301)];
    ui.run();
    ui.get_by_label("Inside");
}
