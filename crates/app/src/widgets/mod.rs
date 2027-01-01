//! Controls that look the same everywhere.

mod buttons;
mod fields;
mod tool_card;

pub use buttons::*;
pub use fields::*;
pub use tool_card::*;

use crate::icons::Icon;
use crate::theme::{RADIUS, Theme, bold};
use eframe::egui::{self, Button, Color32, Response, RichText, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

const LABEL_WIDTH: f32 = 84.0;
const BUTTON: f32 = 30.0;

/// Line of text behind a small icon.
pub fn icon_row(ui: &mut Ui, icon: Icon, color: Color32, text: RichText) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            icon.paint_centered(ui.painter(), rect, 14.0, color);
            ui.add(egui::Label::new(text).wrap());
        });
    });
}

/// Thin line between two rows of a card.
pub fn divider(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme.hover.gamma_multiply(0.6));
}

pub fn title(text: &str) -> RichText {
    RichText::new(text).font(bold(13.5))
}

/// Short explanation in small letters.
pub fn caption(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap());
}

/// Title over the available width that opens and closes what is below it.
pub fn fold(ui: &mut Ui, theme: &Theme, text: &str, is_open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_open, text));
    let color = if response.hovered() { theme.accent } else { theme.text };
    let icon = if is_open { Icon::Down } else { Icon::Right };
    let square = egui::Rect::from_center_size(pos2(rect.left() + 7.0, rect.center().y), vec2(14.0, 14.0));
    icon.paint_centered(ui.painter(), square, 13.0, theme.weak);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), bold(13.5), color);
    ui.painter().galley(pos2(rect.left() + 20.0, rect.center().y - galley.size().y / 2.0), galley, color);
    response
}

/// Group of settings that belong together.
pub fn card<R>(ui: &mut Ui, theme: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    surface(ui, theme.card, theme.card_edge, theme.field, add)
}

/// Block on a card.
pub fn inset<R>(ui: &mut Ui, theme: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    surface(ui, theme.field, theme.sunken_edge, theme.card, add)
}

fn surface<R>(ui: &mut Ui, fill: Color32, edge: Color32, control: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, edge)).corner_radius(RADIUS + 2).inner_margin(10);
    let response = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.weak_bg_fill = control;
        visuals.widgets.inactive.bg_fill = control;
        visuals.text_edit_bg_color = Some(control);
        add(ui)
    });
    ui.add_space(2.0);
    response.inner
}

/// Label on the left, control on the right.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y;
        let (rect, _) = ui.allocate_exact_size(vec2(LABEL_WIDTH, height), Sense::hover());
        let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
        cell.add(egui::Label::new(RichText::new(label).weak()).truncate());
        add(ui)
    })
    .inner
}

/// Equal widths, or by the length of the texts where that would cut one off.
fn tab_widths<'a>(ui: &mut Ui, room: f32, texts: impl Iterator<Item = &'a str>) -> Vec<f32> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = |text: &str| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE).size().x;
    let texts: Vec<f32> = texts.map(width).collect();
    let equal = room / texts.len() as f32;
    let padding = ui.spacing().button_padding.x * 2.0;
    if texts.iter().all(|t| t + padding <= equal) {
        return vec![equal; texts.len()];
    }
    ui.spacing_mut().button_padding.x = 2.0;
    let extra = (room - texts.iter().sum::<f32>()) / texts.len() as f32;
    texts.iter().map(|t| (t + extra).max(10.0)).collect()
}

/// Tabs that share the full width.
pub fn tabs<T: Copy + PartialEq>(ui: &mut Ui, theme: &Theme, current: &mut T, items: &[(T, &str)]) {
    egui::Frame::new().fill(theme.field).corner_radius(RADIUS + 1).inner_margin(3).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 22.0;
        ui.spacing_mut().button_padding.y = 1.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let room = ui.available_width() - 3.0 * (items.len() as f32 - 1.0);
            let widths = tab_widths(ui, room, items.iter().map(|i| i.1));
            for (&(value, label), width) in items.iter().zip(widths) {
                let selected = *current == value;
                let fill = if selected { theme.tint } else { Color32::TRANSPARENT };
                let text = RichText::new(label).color(if selected { theme.on_tint } else { theme.weak });
                if ui.add(Button::selectable(selected, text).fill(fill).min_size(vec2(width, 22.0))).clicked() {
                    *current = value;
                }
            }
        });
    });
}
