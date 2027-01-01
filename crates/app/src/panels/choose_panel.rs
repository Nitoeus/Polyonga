//! Buttons that change what is selected while editing a mesh.

use super::section::extra;
use crate::commands::Command;
use crate::editor::Editor;
use crate::mesh_edit::Element;
use crate::widgets::{card, tile};
use eframe::egui::{Ui, vec2};
use polyonga_core::Session;

const GAP: f32 = 4.0;

const AROUND: &[&str] = &["mesh.grow", "mesh.shrink", "mesh.linked"];
const ALIKE: &[&str] = &["mesh.same_color", "mesh.same_direction", "mesh.same_size"];

/// Rows of commands that fit to points, edges or faces.
pub fn choices(element: Element) -> &'static [&'static [&'static str]] {
    if element == Element::Face { &[AROUND, ALIKE] } else { &[AROUND] }
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, element: Element) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    card(ui, &theme, |ui| {
        if !extra(ui, ed, "mesh.choose") {
            return;
        }
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for row in choices(element) {
            ui.horizontal(|ui| {
                let size = vec2((ui.available_width() - GAP * 2.0) / 3.0, 50.0);
                for id in *row {
                    let command = Command::get(id);
                    let missing = command.needs.missing(ed, session);
                    let key = command.shortcut.map(|s| format!(" ({})", ui.ctx().format_shortcut(&s)));
                    let tip = format!("{}{}", command.about(i18n), key.unwrap_or_default());
                    let button = |ui: &mut Ui| {
                        let name = command.name(i18n);
                        tile(ui, &theme, command.icon, [name, name], false, size).on_hover_text(tip)
                    };
                    let response = ui.add_enabled_ui(missing.is_none(), button).inner;
                    if response.clicked() {
                        ed.act((command.action)(ed, session));
                    }
                    if let Some(reason) = missing {
                        response.on_disabled_hover_text(i18n.t(reason));
                    }
                }
            });
        }
    });
}
