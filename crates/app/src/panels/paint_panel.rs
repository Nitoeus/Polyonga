use super::mesh_panel::{done_bar, symmetry_tabs};
use super::palette::{color32, swatch_button};
use crate::actions::Action;
use crate::editor::Editor;
use crate::widgets::{card, number, percent, row, title};
use eframe::egui::color_picker::{Alpha, color_picker_color32};
use eframe::egui::{Popup, PopupCloseBehavior, RichText, Ui};
use polyonga_core::Swatch;
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::palette::Rgb;

pub fn show(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if done_bar(ui, ed, "painting.title") {
        ed.act(Action::TogglePainting);
    }
    let Some(painting) = &mut ed.painting else { return };
    let [width, height] = painting.body.picture.image.size();
    ui.label(RichText::new(format!("{width} × {height} px")).small().weak());
    let has_color = matches!(painting.tool, PaintTool::Brush | PaintTool::Fill);
    card(ui, &theme, |ui| {
        ui.label(title(i18n.sub("painting", painting.tool.kind())));
        if has_color {
            row(ui, i18n.t("painting.color"), |ui| {
                let swatch = Swatch::new(i18n.t("painting.color"), painting.color);
                let button = swatch_button(ui, &theme, &swatch, 28.0, false);
                let popup = Popup::from_toggle_button_response(&button);
                popup.close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.spacing_mut().slider_width = 200.0;
                    let mut color = color32(painting.color);
                    if color_picker_color32(ui, &mut color, Alpha::Opaque) {
                        painting.color = Rgb([color.r(), color.g(), color.b()]);
                    }
                });
            });
        }
        if painting.tool != PaintTool::Fill {
            number(ui, i18n.t("painting.radius"), &mut painting.radius, 0.005, 0.001..=100.0);
        }
        percent(ui, i18n.t("painting.strength"), &mut painting.strength, 1);
        if painting.tool != PaintTool::Fill {
            percent(ui, i18n.t("painting.softness"), &mut painting.softness, 0);
        }
    });
    let mut axis = painting.symmetry.map(|plane| plane.axis);
    card(ui, &theme, |ui| symmetry_tabs(ui, i18n, &theme, &mut axis));
    if axis != painting.symmetry.map(|plane| plane.axis) {
        painting.set_symmetry(axis);
    }
}
