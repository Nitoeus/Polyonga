//! The first start: the tour and the example projects.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable;
use polyonga::actions::Action;
use polyonga::commands::COMMANDS;
use polyonga::dialogs::Dialog;
use polyonga::i18n::I18n;
use polyonga::tour::Step;
use polyonga::workspace::Workspace;
use polyonga_core::{Example, Lang};

fn step(ui: &Ui) -> Option<Step> {
    ui.state().editor.tour.as_ref().map(|t| t.step())
}

#[test]
fn the_tour_follows_what_the_user_does() {
    let mut ui = open();
    assert_eq!(step(&ui), None, "tests and old users are left alone");
    ui.state_mut().editor.settings.tour = true;
    act(&mut ui, Action::Tour);
    assert_eq!(step(&ui), Some(Step::Look));
    shot(&mut ui, "tour_look");

    ui.state_mut().editor.camera.yaw += 0.4;
    ui.run();
    assert_eq!(step(&ui), Some(Step::Add));
    shot(&mut ui, "tour_add");

    click(&mut ui, "Small house");
    let ground = in_view(&ui, 0.55, 0.6);
    click_at(&mut ui, ground);
    ui.run();
    assert_eq!(step(&ui), Some(Step::Move));
    shot(&mut ui, "tour_move");

    // The step ends when the button is released, not at the first movement.
    let shared = ui.state().shared.clone();
    let id = shared.lock().selection[0];
    ui.drag_at(in_view(&ui, 0.2, 0.9));
    ui.step();
    shared.lock().edit(|doc| doc.get_mut(id).map(|o| o.transform.position.x += 1.0)).unwrap();
    ui.step();
    assert_eq!(step(&ui), Some(Step::Move));
    ui.drop_at(in_view(&ui, 0.2, 0.9));
    ui.run();
    assert_eq!(step(&ui), Some(Step::Color));

    // A ready-made part is a group, so only one piece of it gets the color.
    shared.lock().selection = vec![id];
    act(&mut ui, Action::Frame);
    click(&mut ui, "blue");
    assert!(ui.state().editor.toasts.last().is_some_and(|t| t.contains("Double-click one piece")));
    assert_eq!(step(&ui), Some(Step::Color), "nothing was colored");
    shot(&mut ui, "color_group");
    let roof = in_view(&ui, 0.5, 0.42);
    double_click_at(&mut ui, roof);
    assert_ne!(shared.lock().selection, [id]);
    shot(&mut ui, "tour_color");
    click(&mut ui, "blue");
    assert_eq!(step(&ui), Some(Step::Export));
    shot(&mut ui, "tour_export");
    ui.state_mut().editor.act(Action::Export(polyonga_export::Format::Glb, false));
    ui.run();
    assert!(matches!(ui.state().editor.dialog, Some(Dialog::Model(_))));
    ui.key_press(Key::Escape);
    ui.run();
    assert_eq!(step(&ui), Some(Step::End));
    shot(&mut ui, "tour_end");
    click(&mut ui, "Done");
    assert_eq!((step(&ui), ui.state().editor.settings.tour), (None, false));
}

#[test]
fn the_tour_can_be_skipped() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, false);
    ui.state_mut().editor.settings.tour = true;
    act(&mut ui, Action::Tour);
    for _ in 0..3 {
        click(&mut ui, "İleri");
    }
    assert_eq!(step(&ui), Some(Step::Color));
    shot(&mut ui, "tour_tr");
    click(&mut ui, "Turu geç");
    assert_eq!((step(&ui), ui.state().editor.settings.tour), (None, false));
}

#[test]
fn the_tour_fits_into_a_small_window() {
    let mut ui = start(vec2(760.0, 520.0), Lang::Tr, true);
    shot(&mut ui, "welcome_small");
    act(&mut ui, Action::Tour);
    for _ in 0..5 {
        let view = ui.get_by_label("3D view").rect();
        let card = ui.get_by_label("İleri").rect();
        assert!(view.contains_rect(card), "{card:?} is outside of {view:?}");
        click(&mut ui, "İleri");
    }
    shot(&mut ui, "tour_small");
}

#[test]
fn examples_open_as_new_projects() {
    for lang in [Lang::En, Lang::Tr] {
        let mut ui = start(vec2(1360.0, 840.0), lang, lang == Lang::En);
        shot(&mut ui, if lang == Lang::En { "welcome" } else { "welcome_tr" });
        for example in Example::all() {
            let key = format!("example.{}", example.id);
            assert_eq!(I18n(lang).t(&key), example.name.get(lang));
            assert!(COMMANDS.iter().any(|c| c.id == key), "{key} is not in the menu");
            let name = example.name.get(lang);
            if ui.state().shared.lock().doc().is_empty() {
                ui.get_by_label(name).click();
            } else {
                ui.state_mut().editor.act(Action::Example(&example.id));
            }
            // The last one plays, so there is no end to wait for.
            (0..12).for_each(|_| ui.step());
            let shared = ui.state().shared.clone();
            {
                let session = shared.lock();
                assert!(session.doc().objects().len() > 5 && !session.is_dirty() && session.path.is_none());
                assert_eq!(polyonga::panels::title(&ui.state().editor, &session), name);
            }
            let editor = &ui.state().editor;
            assert_eq!(editor.animating.is_playing, example.has_clips());
            assert_eq!(editor.workspace == Workspace::Animate, example.has_clips());
            if lang == Lang::En {
                shot(&mut ui, &format!("example_{}", example.id));
            }
        }
        // Changes are not thrown away without a question.
        ui.state_mut().editor.animating.stop();
        ui.state_mut().editor.enter(Workspace::Model);
        let shared = ui.state().shared.clone();
        let id = shared.lock().doc().objects()[0].id;
        shared.lock().edit(|doc| doc.delete(&[id])).unwrap();
        act(&mut ui, Action::Example("village"));
        assert!(matches!(ui.state().editor.dialog, Some(Dialog::Unsaved(_))));
        ui.key_press_modifiers(Modifiers::NONE, Key::Escape);
        ui.run();
    }
}
