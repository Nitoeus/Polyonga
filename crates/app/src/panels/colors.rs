//! Panels of the Color workspace.

use super::palette::{add_color, choose, color32, swatch_button, swatch_fields};
use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::{RADIUS, Theme};
use crate::widgets::{card, title, wide_button, wide_icon_button};
use eframe::egui::{FontId, RichText, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2};
use polyonga_core::palette::{MAX_SWATCHES, Rgb};
use polyonga_core::{Palette, Session};

const ROW: f32 = 40.0;
/// Colors that tell the ready-made palettes apart.
const SAMPLES: [&str; 6] = ["red", "orange", "yellow", "grass", "leaf_dark", "blue"];

/// All colors of the project and the ready-made palettes, on the left.
pub fn list(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let active = ed.active_swatch(session);
        let swatches = session.doc().palette.swatches.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for (i, swatch) in swatches.iter().enumerate() {
                if swatch_button(ui, &theme, swatch, 28.0, i == usize::from(active)).clicked() {
                    choose(ed, session, i as u16);
                }
            }
        });
        ui.add_space(4.0);
        let has_space = swatches.len() < MAX_SWATCHES;
        let add = |ui: &mut Ui| wide_icon_button(ui, &theme, Icon::Plus, i18n.t("palette.add"));
        if ui.add_enabled_ui(has_space, add).inner.clicked() {
            add_color(ed, session);
        }
        ui.add_space(10.0);
        ui.label(title(i18n.t("palette.ready")));
        for preset in Palette::presets() {
            let mut palette = Palette::default();
            if palette.apply_preset(&preset.id).is_ok() && preset_row(ui, &theme, preset.name.get(i18n.0), &palette) {
                ed.act(Action::Preset(&preset.id));
            }
        }
    });
}

/// Name and a few colors. Returns whether it was clicked.
fn preset_row(ui: &mut Ui, theme: &Theme, name: &str, palette: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, RADIUS, if response.hovered() { theme.hover } else { theme.raised });
    let galley = painter.layout_no_wrap(name.to_owned(), FontId::proportional(13.0), theme.text);
    painter.galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, theme.text);
    let colors: Vec<Rgb> = SAMPLES.iter().filter_map(|n| Some(palette.get(palette.find(n)?).color)).collect();
    for (i, color) in colors.iter().rev().enumerate() {
        let center = pos2(rect.right() - 18.0 - 15.0 * i as f32, rect.center().y);
        painter.circle_filled(center, 9.0, color32(*color));
    }
    response.clicked()
}

/// Settings of the active color, on the right.
pub fn selected(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let theme = ed.theme();
    let index = ed.active_swatch(session);
    let used = session.doc().objects().iter().filter(|o| o.colors.contains(&index)).count();
    card(ui, &theme, |ui| {
        ui.label(title(ed.i18n().t("palette.selected")));
        swatch_fields(ui, ed, session, index);
    });
    let text = ed.i18n().t("palette.used").replace("{count}", &used.to_string());
    ui.label(RichText::new(text).small().weak());
    if wide_button(ui, ed.i18n().t("action.turntable")).clicked() {
        ed.act(Action::Turntable);
    }
}
