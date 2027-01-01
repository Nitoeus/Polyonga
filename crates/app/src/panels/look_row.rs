//! Buttons that copy the look of a shape to others.

use super::menus::named;
use crate::commands::Command;
use crate::editor::Editor;
use crate::widgets::button_pair;
use eframe::egui::Ui;
use polyonga_core::Session;

/// Copy and paste below the colors of a shape.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let i18n = ed.i18n();
    let texts = [i18n.t("look.copy_short"), i18n.t("look.paste_short")];
    if let Some(i) = button_pair(ui, texts, [true, ed.look.is_some()]) {
        run(ed, session, ["look.copy", "look.paste"][i]);
    }
}

/// Entries of the menu of the right mouse button. Modifiers are only offered when there are any.
pub fn menu(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let has_modifiers = ed.look.as_ref().is_some_and(|look| look.has_modifiers());
    let last = has_modifiers.then_some("look.paste_all");
    for id in ["look.copy", "look.paste"].into_iter().chain(last) {
        named(ui, ed, session, id, ed.i18n().t(id));
    }
}

fn run(ed: &mut Editor, session: &Session, id: &str) {
    let action = (Command::get(id).action)(ed, session);
    ed.act(action);
}
