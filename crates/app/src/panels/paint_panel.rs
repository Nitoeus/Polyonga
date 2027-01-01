use super::brush_preview;
use super::mesh_panel::{done_bar, symmetry_tabs};
use super::palette::{color32, swatch_button};
use super::tool_cards::choice_card;
use crate::actions::Action;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::painting::Painting;
use crate::theme::Theme;
use crate::widgets::{caption, card, percent, size_slider, title};
use eframe::egui::color_picker::{Alpha, color_picker_color32};
use eframe::egui::{Popup, PopupCloseBehavior, RichText, Ui, vec2};
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::palette::Rgb;
use polyonga_core::{Session, Swatch};

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if done_bar(ui, ed, "painting.title") {
        ed.act(Action::TogglePainting);
    }
    let Some(tool) = ed.painting.as_ref().map(|p| p.tool) else { return };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        for other in PaintTool::ALL {
            let id = format!("painting.{}", other.kind());
            choice_card(ui, ed, session, [&id, &id], other == tool);
        }
    });
    ui.add_space(4.0);
    let Some(painting) = &mut ed.painting else { return };
    if tool.has_color() {
        card(ui, &theme, |ui| color(ui, i18n, &theme, &mut painting.color, &ed.used_colors));
    }
    card(ui, &theme, |ui| tip(ui, i18n, &theme, painting));
    let mut axis = painting.symmetry.map(|plane| plane.axis);
    card(ui, &theme, |ui| symmetry_tabs(ui, i18n, &theme, &mut axis));
    if axis != painting.symmetry.map(|plane| plane.axis) {
        painting.set_symmetry(axis);
    }
    let [width, height] = painting.body.picture.image.size();
    ui.label(RichText::new(format!("{width} × {height} px")).small().weak());
}

/// The color of the brush, and those that were used before.
fn color(ui: &mut Ui, i18n: I18n, theme: &Theme, color: &mut Rgb, used: &[Rgb]) {
    ui.label(title(i18n.t("painting.color")));
    ui.horizontal(|ui| {
        let button = swatch_button(ui, theme, &Swatch::new(i18n.t("painting.color"), *color), 40.0, false);
        let popup = Popup::from_toggle_button_response(&button);
        popup.close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.spacing_mut().slider_width = 200.0;
            let mut chosen = color32(*color);
            if color_picker_color32(ui, &mut chosen, Alpha::Opaque) {
                *color = Rgb([chosen.r(), chosen.g(), chosen.b()]);
            }
        });
        ui.vertical(|ui| caption(ui, i18n.t("tip.painting.color")));
    });
    if used.is_empty() {
        return;
    }
    ui.label(RichText::new(i18n.t("painting.used")).small().weak());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        for old in used {
            if swatch_button(ui, theme, &Swatch::new(old.hex(), *old), 24.0, old == color).clicked() {
                *color = *old;
            }
        }
    });
}

/// Size and edge of the brush. Filling only has a strength.
fn tip(ui: &mut Ui, i18n: I18n, theme: &Theme, painting: &mut Painting) {
    let is_fill = painting.tool == PaintTool::Fill;
    if !is_fill {
        ui.label(title(i18n.t("painting.tip")));
        brush_preview::show(ui, theme, painting);
        let sizes = painting.sizes();
        size_slider(ui, i18n.t("painting.radius"), &mut painting.radius, sizes);
    }
    percent(ui, i18n.t("painting.strength"), &mut painting.strength, 1);
    if !is_fill {
        percent(ui, i18n.t("painting.softness"), &mut painting.softness, 0);
        caption(ui, i18n.t("painting.keys"));
    }
}
