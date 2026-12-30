//! Menus, dialogs, languages and layouts.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, Role, vec2};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::dialogs::{Dialog, Next};
use polyonga::editor::LeftTab;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::{Lang, Object, ObjectModifier};

/// A small scene built from the built-in kits.
fn village(ui: &mut Ui) {
    let kits = ui.state().editor.library.kits.clone();
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut x = -3.0;
    for (kit, count) in [("nature", 5), ("furniture", 3), ("vehicles", 1)] {
        for part in kits.iter().find(|k| k.id == kit).unwrap().parts.iter().take(count) {
            session.edit(|doc| doc.add_part(part, Vec3::new(x, 0.0, (x * 1.7).sin() * 2.0), Lang::En)).unwrap();
            x += 1.6;
        }
    }
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
}

#[test]
fn shows_every_panel() {
    let mut ui = open();
    shot(&mut ui, "start");
    village(&mut ui);
    shot(&mut ui, "village");
    ui.state_mut().editor.left_tab = LeftTab::Scene;
    ui.run();
    shot(&mut ui, "scene");
    for (title, name) in [("Parts and shapes", "parts"), ("Shapes", "shapes"), ("AI assistant", "chat")] {
        click(&mut ui, title);
        shot(&mut ui, name);
    }
}

#[test]
fn works_in_turkish_light_and_small() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, false);
    village(&mut ui);
    {
        let shared = ui.state().shared.clone();
        let mut session = shared.lock();
        let mut object = Object::new("Kule", Some(Shape::all().remove(1)));
        object.modifiers = vec![ObjectModifier::Geometry(Modifier::all().remove(0))];
        let id = session.edit(|doc| doc.add(object)).unwrap();
        session.selection = vec![id];
    }
    ui.run();
    shot(&mut ui, "turkish");
    drop(ui);
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, true);
    village(&mut ui);
    assert!(ui.get_by_label("3D view").rect().width() > 300.0);
    shot(&mut ui, "small");
    // More colors than fit are behind a button.
    {
        let shared = ui.state().shared.clone();
        let mut session = shared.lock();
        let copies = session.doc().palette.swatches.clone();
        session
            .edit(|doc| {
                doc.palette.swatches.extend(copies);
                Ok(())
            })
            .unwrap();
    }
    // The bar needs a moment to find its new place.
    ui.run_steps(4);
    let shown = |ui: &Ui| ui.query_all_by_role(Role::Button).filter(|n| n.rect().size() == vec2(18.0, 18.0)).count();
    let before = shown(&ui);
    click(&mut ui, "Tüm renkleri göster");
    assert!(shown(&ui) > before);
    shot(&mut ui, "small_colors");
}

#[test]
fn opens_every_dialog() {
    let mut ui = open();
    village(&mut ui);
    for (action, name) in [(Action::Settings, "settings"), (Action::Help, "help"), (Action::Picture, "picture")] {
        ui.state_mut().editor.act(action);
        ui.run();
        assert!(ui.state().editor.dialog.is_some(), "{name}");
        shot(&mut ui, name);
        ui.key_press(Key::Escape);
        ui.run();
        assert!(ui.state().editor.dialog.is_none(), "{name}");
    }
    ui.state_mut().editor.settings.recent = vec!["C:/models/castle.polyonga".into()];
    ui.get_by_role_and_label(Role::Button, "Export").click();
    ui.run_steps(4);
    shot(&mut ui, "menu_export");
    ui.key_press(Key::Escape);
    ui.run_steps(4);
    let menus = [("Edit", "menu_edit", "Duplicate"), ("View", "menu_view", "Dark theme"), ("File", "menu", "Save as…")];
    for (menu, name, entry) in menus {
        ui.get_by_role_and_label(Role::Button, "Menu").click();
        ui.run_steps(4);
        // The label ends with an arrow, and other buttons contain the same word.
        let found =
            ui.query_all_by_label_contains(menu).map(|n| n.rect()).find(|r| r.left() < 260.0 && r.top() < 160.0);
        let place = found.expect("the menu is open").center();
        click_at(&mut ui, place);
        ui.run_steps(4);
        assert!(ui.query_all_by_label_contains(entry).next().is_some(), "{entry}");
        shot(&mut ui, name);
        ui.key_press(Key::Escape);
        ui.run_steps(4);
        assert!(ui.query_by_label_contains("File").is_none(), "Escape closes the menu");
    }
}

#[test]
fn asks_before_losing_changes() {
    let mut ui = open();
    village(&mut ui);
    ui.key_press_modifiers(Modifiers::COMMAND, Key::N);
    ui.run();
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Unsaved(Next::New))));
    click(&mut ui, "Cancel");
    assert!(object_count(&ui) > 0);
    ui.key_press_modifiers(Modifiers::COMMAND, Key::N);
    ui.run();
    click(&mut ui, "Don't save");
    assert_eq!(object_count(&ui), 0);
}

#[test]
fn saves_own_parts() {
    let mut ui = open();
    village(&mut ui);
    let first = ui.state().shared.lock().doc().objects()[0].id;
    ui.state().shared.lock().selection = vec![first];
    let name = "My tree".to_owned();
    ui.state_mut().editor.dialog = Some(Dialog::SavePart { kit: "My parts".into(), name });
    ui.run();
    shot(&mut ui, "save_part");
    click(&mut ui, "Save");
    assert!(ui.state().editor.dialog.is_none());
    assert_eq!(ui.state().editor.kit, "my_parts");
    let kit = ui.state().editor.library.kits.iter().find(|k| k.id == "my_parts").unwrap().clone();
    assert!(kit.path.unwrap().starts_with(data_dir()));
    ui.get_by_label("My tree");
}

#[test]
fn typing_does_not_trigger_shortcuts() {
    let mut ui = open();
    village(&mut ui);
    let count = object_count(&ui);
    let first = ui.state().shared.lock().doc().objects()[0].id;
    ui.state().shared.lock().selection = vec![first];
    ui.run();
    ui.state_mut().editor.search.clear();
    ui.get_by_role_and_label(Role::TextInput, "Search parts and shapes").focus();
    ui.run();
    ui.key_press(Key::Delete);
    ui.run();
    assert_eq!(object_count(&ui), count);
}

#[test]
fn panel_keeps_its_width_with_long_numbers() {
    let mut ui = open();
    village(&mut ui);
    let first = ui.state().shared.lock().doc().objects()[0].id;
    ui.state().shared.lock().selection = vec![first];
    ui.run();
    let width = |ui: &Ui| ui.get_by_role_and_label(Role::TextInput, "Name").rect().width();
    let before = width(&ui);
    {
        let shared = ui.state().shared.clone();
        let mut session = shared.lock();
        let id = session.doc().objects()[0].id;
        let mut transform = session.doc().get(id).unwrap().transform;
        transform.position = Vec3::new(-1234.567, 9876.543, -4321.987);
        session.edit(|doc| doc.set_transform(id, transform)).unwrap();
        session.selection = vec![id];
    }
    ui.run();
    assert_eq!(width(&ui), before);
}

#[test]
fn keeps_the_view_still_and_offers_commands() {
    let mut ui = open();
    ui.get_by_role_and_label(Role::Button, "Scene");
    village(&mut ui);
    let view = ui.get_by_label("3D view").rect();
    assert!(ui.query_by_role_and_label(Role::Button, "Transform").is_none(), "nothing is selected");
    let count = object_count(&ui);
    let first = ui.state().shared.lock().doc().objects()[0].id;
    ui.state().shared.lock().selection = vec![first];
    ui.run();
    assert_eq!(ui.get_by_label("3D view").rect(), view);
    shot(&mut ui, "selected");

    click(&mut ui, "Duplicate");
    assert!(object_count(&ui) > count);
    click(&mut ui, "Delete");
    assert_eq!(object_count(&ui), count);
    assert!(ui.query_by_role_and_label(Role::Button, "Duplicate").is_none());

    ui.state().shared.lock().selection = vec![first];
    ui.run();
    ui.get_by_label("Position X");
    click(&mut ui, "Transform");
    assert!(ui.query_by_label("Position X").is_none());
    assert!(ui.state().editor.settings.closed.contains("prop.transform"));
    click(&mut ui, "Transform");
    ui.get_by_label("Position X");
    click(&mut ui, "Hide properties");
    assert!(ui.query_by_role_and_label(Role::Button, "Transform").is_none());
    shot(&mut ui, "selected_hidden");
    click(&mut ui, "Show properties");
    ui.get_by_label("Position X");
}

#[test]
fn fits_into_a_small_window() {
    let mut ui = start(vec2(800.0, 540.0), Lang::Tr, true);
    village(&mut ui);
    let first = ui.state().shared.lock().doc().objects()[0].id;
    ui.state().shared.lock().selection = vec![first];
    ui.run();
    shot(&mut ui, "small_selected");
    let view = ui.get_by_label("3D view").rect();
    assert!(view.contains_rect(ui.get_by_role_and_label(Role::Button, "Seç (Q)").rect()));
    let hide = ui.get_by_role_and_label(Role::Button, "Özellikleri gizle").rect();
    assert!(view.right() < hide.left());
    // Above the selection, and next to its name in the panel.
    for name in ["Çoğalt", "Sil"] {
        let places: Vec<_> = ui.query_all_by_role_and_label(Role::Button, name).map(|b| b.rect()).collect();
        assert!(places.iter().any(|r| view.contains_rect(*r)), "{name}");
        assert!(places.iter().any(|r| r.left() > view.right() && r.right() <= hide.left()), "{name}");
    }
}

/// The smallest window has every color, the names of the tools and sliders.
#[test]
fn hides_nothing_in_the_smallest_window() {
    for (width, height, lang, name) in [
        (1360.0, 840.0, Lang::En, "full"),
        (760.0, 520.0, Lang::Tr, "smallest"),
        (760.0, 520.0, Lang::En, "smallest_en"),
    ] {
        let mut ui = start(vec2(width, height), lang, true);
        village(&mut ui);
        {
            let shared = ui.state().shared.clone();
            let mut session = shared.lock();
            let mut object = Object::new("Tower", Some(Shape::all().remove(1)));
            object.smooth = 30.0;
            let id = session.edit(|doc| doc.add(object)).unwrap();
            session.selection = vec![id];
        }
        ui.run();
        shot(&mut ui, name);
        let window = ui.ctx.content_rect();
        let view = ui.get_by_label("3D view").rect();
        let session = ui.state().shared.clone();
        for swatch in &session.lock().doc().palette.swatches {
            let is_shown = ui.query_all_by_label(&swatch.name).any(|n| view.contains_rect(n.rect()));
            assert!(is_shown, "{name}: {}", swatch.name);
        }
        let sliders: Vec<_> = ui.query_all_by_role(Role::Slider).map(|n| n.rect()).collect();
        assert!(!sliders.is_empty(), "{name}");
        assert!(sliders.iter().all(|r| r.width() > 50.0 && r.right() <= window.right()), "{name}: {sliders:?}");
    }
}
