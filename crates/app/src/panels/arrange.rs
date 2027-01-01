//! Buttons that line things up, one row for each direction.

use crate::commands::Command;
use crate::editor::Editor;
use crate::widgets::{caption, card, name, title};
use eframe::egui::{Button, RichText, Ui, vec2};
use polyonga_core::Session;

/// Direction with its commands: start, middle, end and even spacing.
const ROWS: [(&str, [&str; 4]); 3] = [
    ("align.x", ["align.x_start", "align.x_middle", "align.x_end", "align.x_spread"]),
    ("align.y", ["align.y_start", "align.y_middle", "align.y_end", "align.y_spread"]),
    ("align.z", ["align.z_start", "align.z_middle", "align.z_end", "align.z_spread"]),
];

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("align.title")));
        caption(ui, i18n.t("tip.align.title"));
        for (direction, ids) in ROWS {
            ui.label(RichText::new(i18n.t(direction)).small().weak());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.x = 3.0;
                let size = vec2(((ui.available_width() - 12.0) / 4.0).floor(), 26.0);
                let words = match direction {
                    "align.y" => ["align.bottom", "align.middle", "align.top", "align.spread"],
                    _ => ["align.start", "align.middle", "align.end", "align.spread"],
                };
                for (id, word) in ids.into_iter().zip(words) {
                    let command = Command::get(id);
                    let is_ready = command.needs.missing(ed, session).is_none();
                    let button = Button::new(RichText::new(i18n.t(word)).size(12.0)).truncate();
                    let response = ui.add_enabled_ui(is_ready, |ui| ui.add_sized(size, button)).inner;
                    name(ui, &response, i18n.t(id));
                    if response.on_hover_text(i18n.t(id)).clicked() {
                        ed.act((command.action)(ed, session));
                    }
                }
            });
        }
    });
}
