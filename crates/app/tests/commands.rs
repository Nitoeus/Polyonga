//! The list of commands, its search, and the workspaces.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, Role, vec2};
use egui_kittest::kittest::Queryable;
use polyonga::actions::Action;
use polyonga::commands::search::{Entry, find};
use polyonga::commands::{COMMANDS, Mcp};
use polyonga::dialogs::Dialog;
use polyonga::editor::{Editor, LeftTab, Tool};
use polyonga::i18n::I18n;
use polyonga::panels::SHAPES;
use polyonga::workspace::Workspace;
use polyonga_core::geometry::{DEFAULT_SMOOTH, Modifier, Shape};
use polyonga_core::{Lang, Object, Session};
use std::collections::HashSet;

fn add(ui: &mut Ui, shape: Shape) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let id = session.edit(|doc| doc.add(Object::new("thing", Some(shape)))).unwrap();
    session.selection = vec![id];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
}

fn smooth(ui: &Ui) -> f32 {
    ui.state().shared.lock().doc().objects()[0].smooth
}

#[test]
fn every_command_has_a_tool_or_a_reason() {
    let tools: HashSet<_> = polyonga_ai::tools::definitions().iter().map(|t| t.name).collect();
    for command in COMMANDS {
        match command.mcp {
            Mcp::Tool(name) => assert!(tools.contains(name), "{} names the unknown tool {name}", command.id),
            Mcp::Person(reason) => assert!(reason.len() > 10, "{}", command.id),
        }
    }
}

#[test]
fn commands_are_named_once() {
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    for command in COMMANDS {
        assert!(ids.insert(command.id), "{} is listed twice", command.id);
        assert!(I18n::has(command.id) && I18n::has(command.group), "{}", command.id);
        // Numbers choose a view, or points, edges and faces while editing them.
        if let Some(shortcut) = command.shortcut {
            assert!(keys.insert((shortcut, command.id.starts_with("mesh."))), "{} shares its key", command.id);
        }
    }
    let mut known: HashSet<String> = ids.iter().map(|id| format!("search.{id}")).collect();
    known.extend(Shape::all().iter().map(|s| format!("search.shape.{}", s.kind())));
    known.extend(Modifier::all().iter().map(|m| format!("search.modifier.{}", m.kind())));
    known.insert("search.hint".into());
    let text = include_str!("../../../assets/i18n/en.json");
    let texts: std::collections::HashMap<String, String> = serde_json::from_str(text).unwrap();
    let unused: Vec<_> = texts.keys().filter(|k| k.starts_with("search.") && !known.contains(*k)).collect();
    assert!(unused.is_empty(), "words for nothing: {unused:?}");
}

#[test]
fn finds_things_in_both_languages() {
    data_dir();
    let mut editor = Editor::new(Default::default());
    let session = Session::default();
    for (lang, query, wanted) in [
        (Lang::Tr, "yuvarlak", "Yuvarlak kutu"),
        (Lang::Tr, "YUVARLAK KU", "Yuvarlak kutu"),
        (Lang::Tr, "ic\u{327}e al", "\u{130}çe al"),
        (Lang::Tr, "küp", "Kutu"),
        (Lang::Tr, "sphere", "Küre"),
        (Lang::Tr, "geri", "Geri al"),
        (Lang::En, "kutu", "Box"),
        (Lang::En, "mirror", "Mirror"),
        (Lang::En, "donut", "Ring"),
        (Lang::En, "unity", "GLB for game engines…"),
        (Lang::En, "eyedropper", "Pick a color"),
        (Lang::En, "tree", "Tree"),
    ] {
        editor.settings.lang = lang;
        let found = find(query, &editor, &session, 5);
        let names: Vec<_> = found.iter().map(|e| e.name(I18n(lang))).collect();
        assert!(names.contains(&wanted), "{query}: {names:?}");
    }
    assert!(find("qwxyz", &editor, &session, 5).is_empty());
    assert!(!find("", &editor, &session, 9).is_empty());
    let first = &find("rounded", &editor, &session, 1)[0];
    assert!(matches!(first, Entry::Shape(Shape::RoundedBox(_))));
}

fn search_for(ui: &mut Ui, text: &str) {
    ui.key_press_modifiers(Modifiers::COMMAND, Key::K);
    ui.run();
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Search(_))));
    ui.get_by_role_and_label(Role::TextInput, "Search").type_text(text);
    ui.run();
}

#[test]
fn search_runs_commands() {
    let mut ui = open();
    search_for(&mut ui, "group");
    shot(&mut ui, "search_missing");
    ui.key_press(Key::Enter);
    ui.run();
    assert!(ui.state().editor.dialog.is_some(), "nothing is selected, so nothing happens");
    ui.key_press(Key::Escape);
    ui.run();
    assert!(ui.state().editor.dialog.is_none());

    search_for(&mut ui, "round");
    shot(&mut ui, "search");
    ui.key_press(Key::Enter);
    ui.run();
    assert!(ui.state().editor.dialog.is_none() && ui.state().editor.placing.is_some());
    let place = in_view(&ui, 0.5, 0.6);
    click_at(&mut ui, place);
    assert_eq!(smooth(&ui), DEFAULT_SMOOTH, "a rounded box starts smooth");
    shot(&mut ui, "rounded_box");

    click(&mut ui, "Search");
    ui.get_by_role_and_label(Role::TextInput, "Search").type_text("flat");
    ui.run();
    click(&mut ui, "Flat look");
    ui.run();
    assert_eq!(smooth(&ui), 0.0);
}

#[test]
fn shapes_become_smooth() {
    let mut ui = open();
    add(&mut ui, Shape::Cylinder(Default::default()));
    shot(&mut ui, "look_flat");
    click(&mut ui, "Smooth");
    assert_eq!(smooth(&ui), DEFAULT_SMOOTH);
    ui.get_by_role_and_label(Role::SpinButton, "Sharp above °");
    shot(&mut ui, "look_smooth");
    ui.state_mut().editor.act(Action::Undo);
    ui.run();
    assert_eq!(smooth(&ui), 0.0);
}

#[test]
fn workspaces_bring_their_own_tools() {
    let mut ui = open();
    add(&mut ui, Shape::Box(Default::default()));
    show_shapes(&mut ui);
    ui.run();
    let view = ui.get_by_label("3D view").rect();
    click(&mut ui, "Color");
    assert_eq!(ui.state().editor.workspace, Workspace::Color);
    assert_eq!(ui.state().editor.tool, Tool::Paint);
    assert_eq!(ui.get_by_label("3D view").rect(), view, "the view stays where it is");
    assert!(ui.query_by_role_and_label(Role::Button, "Move (W)").is_none());
    ui.get_by_role_and_label(Role::SpinButton, "Metal");
    shot(&mut ui, "color");

    // Paints one color, then picks it up again.
    click(&mut ui, "red");
    let brush = ui.state().editor.swatch;
    let middle = in_view(&ui, 0.5, 0.55);
    click_at(&mut ui, middle);
    let colors = ui.state().shared.lock().doc().objects()[0].colors.clone();
    assert!(colors.contains(&brush), "{colors:?}");
    ui.state_mut().editor.swatch = 0;
    click(&mut ui, "Pick a color");
    click_at(&mut ui, middle);
    assert_eq!((ui.state().editor.swatch, ui.state().editor.tool), (brush, Tool::Paint));

    click(&mut ui, "Autumn");
    ui.key_press(Key::W);
    ui.run();
    let editor = &ui.state().editor;
    assert_eq!((editor.workspace, editor.tool), (Workspace::Model, Tool::Move));
    assert_eq!((editor.left_tab, editor.kit.as_str()), (LeftTab::Add, SHAPES));
}

#[test]
fn workspaces_fit_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, false);
    add(&mut ui, Shape::Box(Default::default()));
    shot(&mut ui, "small_model");
    let switch = ui.get_by_role_and_label(Role::Button, "Renk").rect();
    let search = ui.get_by_role_and_label(Role::Button, "Ara (Ctrl+K)").rect();
    let undo = ui.get_by_role_and_label(Role::Button, "Geri al").rect();
    assert!(undo.right() < switch.left() && switch.right() < search.left(), "{switch} {undo} {search}");
    click(&mut ui, "Renk");
    shot(&mut ui, "small_color");
    ui.get_by_role_and_label(Role::Button, "Boya (B)");
}
