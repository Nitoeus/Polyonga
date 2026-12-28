//! Where the user writes to the AI.

use crate::editor::Editor;
use crate::theme::PANEL_RADIUS;
use crate::widgets::{name, primary_button};
use eframe::egui::{Align, Frame, Id, Key, Label, Layout, Modifiers, RichText, ScrollArea, Stroke, TextEdit, Ui, vec2};
use polyonga_core::Session;

pub enum Wish {
    Send,
    Stop,
}

/// Shows the field for `input` and what the message will refer to.
pub fn show(ui: &mut Ui, ed: &Editor, session: &Session, input: &mut String, is_busy: bool) -> Option<Wish> {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let id = Id::unique("chat input");
    let is_focused = ui.memory(|m| m.has_focus(id));
    // Enter sends, Shift+Enter starts a new line.
    let is_sent = is_focused && !is_busy && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let is_ready = !input.trim().is_empty();
    let mut wish = (is_sent && is_ready).then_some(Wish::Send);
    let edge = if is_focused { theme.sunken_edge.lerp_to_gamma(theme.accent, 0.4) } else { theme.sunken_edge };
    let frame = Frame::new().fill(theme.sunken).stroke(Stroke::new(1.0, edge)).corner_radius(PANEL_RADIUS);
    frame.inner_margin(8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ScrollArea::vertical().id_salt("chat input area").max_height(140.0).show(ui, |ui| {
            let field = TextEdit::multiline(input).id(id).hint_text(i18n.t("chat.hint")).frame(Frame::NONE);
            let field = ui.add(field.desired_rows(2).desired_width(f32::INFINITY));
            name(ui, &field, i18n.t("chat.hint"));
        });
        let size = vec2(ui.available_width(), 30.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            if is_busy {
                if ui.button(i18n.t("chat.stop")).clicked() {
                    wish = Some(Wish::Stop);
                }
                ui.spinner();
            } else {
                let send = ui.add_enabled_ui(is_ready, |ui| primary_button(ui, &theme, i18n.t("chat.send")));
                if send.inner.clicked() {
                    wish = Some(Wish::Send);
                }
            }
            let selected = match session.selection[..] {
                [] => return,
                [id] => session.doc().get(id).map(|o| o.name.clone()).unwrap_or_default(),
                _ => session.selection.len().to_string(),
            };
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = i18n.t("chat.selected").replace("{name}", &selected);
                ui.add(Label::new(RichText::new(text).small().weak()).truncate());
            });
        });
    });
    wish
}
