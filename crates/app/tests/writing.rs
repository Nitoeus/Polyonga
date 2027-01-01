//! Written texts in the window.

mod common;

use common::*;
use eframe::egui::accesskit::Role;
use eframe::egui::vec2;
use egui_kittest::kittest::Queryable;
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::shape::Text;
use polyonga_core::{Lang, Object, ObjectId};

fn text(ui: &Ui, id: ObjectId) -> Text {
    match &ui.state().shared.lock().doc().get(id).unwrap().shape {
        Some(Shape::Text(text)) => text.clone(),
        other => panic!("{other:?}"),
    }
}

/// Adds a text, selects it and looks at it from the front.
fn write(ui: &mut Ui, words: &str) -> ObjectId {
    let shared = ui.state().shared.clone();
    let id = {
        let mut session = shared.lock();
        let shape = Shape::Text(Text { text: words.into(), ..Default::default() });
        let mut object = Object::new("sign", Some(shape));
        object.colors = vec![23, 0];
        let id = session.edit(|doc| doc.add(object)).unwrap();
        session.selection.clear();
        ui.state_mut().editor.frame(&session);
        session.selection = vec![id];
        id
    };
    ui.run();
    id
}

#[test]
fn a_text_is_typed_in_the_panel() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let id = write(&mut ui, "ABC");
    let field = || "Yaz\u{131}";
    ui.get_by_label(field()).click();
    ui.run();
    ui.get_by_label(field()).type_text("\u{e7}\u{131}\u{11f}");
    ui.run();
    assert!(text(&ui, id).text.contains("\u{e7}\u{131}\u{11f}"), "{}", text(&ui, id).text);
    // A letter that the font does not have is refused with a message, and the text stays.
    let known = text(&ui, id);
    ui.get_by_label(field()).type_text("\u{1F600}");
    ui.run();
    assert_eq!(text(&ui, id), known);
    assert!(ui.query_all_by_label_contains("Bu yaz\u{131} tipinde \u{15f}u harf yok").next().is_some());
}

#[test]
fn a_sign_looks_right() {
    let mut ui = start(vec2(1360.0, 840.0), Lang::Tr, true);
    let id = write(&mut ui, "\u{c7}ay Oca\u{11f}\u{131}\n&\u{15e}ekerci 80");
    let camera = &mut ui.state_mut().editor.camera;
    (camera.yaw, camera.pitch) = (0.35, 0.2);
    shot(&mut ui, "text_front");
    ui.get_by_role_and_label(Role::ComboBox, "Yaz\u{131} tipi").click();
    ui.run();
    shot(&mut ui, "text_fonts");
    click(&mut ui, "Impact");
    assert_eq!(text(&ui, id).font, "Impact");
    shot(&mut ui, "text_impact");
}
