//! Tells which copies change together with the selected object.

use crate::actions::{Action, LinkAction, linked};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::{about_tool, button_row, card};
use eframe::egui::Ui;
use polyonga_core::Session;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let count = linked(session).len();
    if count < 2 {
        return;
    }
    let (i18n, theme) = (ed.i18n(), ed.theme());
    card(ui, &theme, |ui| {
        let name = format!("{count} {}", i18n.t("link.count"));
        about_tool(ui, &theme, "action.duplicate_linked", Icon::Linked, &name, i18n.t("link.about"));
        match button_row(ui, &[i18n.t("link.select"), i18n.t("link.unlink")]) {
            Some(0) => ed.act(Action::Link(LinkAction::SelectAll)),
            Some(_) => ed.act(Action::Link(LinkAction::Unlink)),
            None => {}
        }
    });
}
