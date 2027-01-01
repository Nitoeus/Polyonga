//! Page of the Color workspace: three ways to color a model, and the settings of the chosen one.

use super::inspector::header;
use super::tool_cards::choice_card;
use super::{colors, texture_panel};
use crate::editor::{Editor, Tool};
use crate::theme::bold;
use crate::widgets::{caption, card};
use eframe::egui::{RichText, Ui};
use polyonga_core::Session;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    header(ui, ed, false, |ui| {
        ui.label(RichText::new(i18n.t("color.how")).font(bold(15.0)));
    });
    // Settings for baking need all the room.
    if ed.baking.is_none() {
        let is_part = !ed.uv.is_open && matches!(ed.tool, Tool::Paint | Tool::Pick);
        let is_brush = ed.tool == Tool::Canvas;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            choice_card(ui, ed, session, ["tool.paint", "color.part"], is_part);
            choice_card(ui, ed, session, ["action.paint", "color.brush"], is_brush);
            choice_card(ui, ed, session, ["color.picture", "color.picture"], ed.uv.is_open);
        });
        ui.add_space(4.0);
        if is_brush {
            card(ui, &theme, |ui| caption(ui, i18n.t("color.choose")));
            return;
        }
    }
    if ed.uv.is_open {
        texture_panel::show(ui, ed, session);
    } else {
        colors::selected(ui, ed, session);
    }
}
