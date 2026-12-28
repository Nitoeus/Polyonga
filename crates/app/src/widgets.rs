use crate::icons::Icon;
use crate::theme::{RADIUS, Theme, bold};
use eframe::egui::{
    self, Button, Color32, DragValue, Response, RichText, Role, Sense, Stroke, TextEdit, TextStyle, Ui, WidgetInfo,
    emath::Numeric, pos2, vec2,
};
use glam::Vec3;
use std::ops::RangeInclusive;

const LABEL_WIDTH: f32 = 84.0;
const BUTTON: f32 = 30.0;

/// Square button with an icon. The tooltip is also its accessible name.
pub fn icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, tip: &str, selected: bool) -> Response {
    sized_icon_button(ui, theme, icon, tip, selected, 30.0)
}

pub fn small_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, tip: &str) -> Response {
    sized_icon_button(ui, theme, icon, tip, false, 22.0)
}

pub fn sized_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, tip: &str, selected: bool, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, tip));
    if ui.is_rect_visible(rect) {
        let fill = match (selected, response.hovered() && enabled) {
            (true, _) => theme.accent,
            (false, true) => theme.hover,
            (false, false) => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, RADIUS, fill);
        let color = if selected { theme.on_accent } else { theme.text };
        let color = if enabled { color } else { theme.weak.gamma_multiply(0.5) };
        icon.paint_centered(ui.painter(), rect, size * 0.56, color);
    }
    response.on_hover_text(tip)
}

/// Button in the accent color for the main action of a window.
pub fn primary_button(ui: &mut Ui, theme: &Theme, text: &str) -> Response {
    ui.add(accent_button(theme, text))
}

pub fn accent_button<'a>(theme: &Theme, text: &str) -> Button<'a> {
    let text = RichText::new(text).font(bold(13.5)).color(theme.on_accent);
    Button::new(text).fill(theme.accent).min_size(vec2(0.0, BUTTON))
}

/// Button over the full width with centered text.
pub fn wide_button(ui: &mut Ui, text: &str) -> Response {
    let size = vec2(ui.available_width(), BUTTON);
    ui.add_sized(size, Button::new(text).truncate())
}

/// Button over the full width with an icon in front of the text.
pub fn wide_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, text: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), BUTTON + 4.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let fill = if response.hovered() { theme.hover } else { theme.raised };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), TextStyle::Button.resolve(ui.style()), theme.text);
    let left = rect.center().x - (galley.size().x + 24.0) / 2.0;
    let square = egui::Rect::from_center_size(pos2(left + 8.0, rect.center().y), vec2(16.0, 16.0));
    icon.paint_centered(ui.painter(), square, 15.0, theme.accent);
    ui.painter().galley(pos2(left + 24.0, rect.center().y - galley.size().y / 2.0), galley, theme.text);
    response
}

/// Quiet button with an icon in its own color.
pub fn icon_chip(ui: &mut Ui, theme: &Theme, icon: Icon, color: Color32, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), TextStyle::Button.resolve(ui.style()), theme.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 38.0, BUTTON), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let fill = if response.hovered() { theme.hover } else { theme.card };
    ui.painter().rect(rect, RADIUS, fill, Stroke::new(1.0, theme.card_edge), egui::StrokeKind::Inside);
    let square = egui::Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(16.0, 16.0));
    icon.paint_centered(ui.painter(), square, 15.0, color);
    ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley, theme.text);
    response
}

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

/// Check box that shows its state in the accent color.
pub fn check(ui: &mut Ui, theme: &Theme, value: &mut bool, text: impl Into<RichText>) -> Response {
    let text: RichText = text.into();
    let label = text.text().to_owned();
    let galley = egui::WidgetText::from(text).into_galley(ui, None, ui.available_width() - 26.0, TextStyle::Body);
    let size = vec2(26.0 + galley.size().x, galley.size().y.max(24.0));
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let (enabled, checked) = (ui.is_enabled(), *value);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, checked, &label));
    let square = egui::Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), vec2(18.0, 18.0));
    let fill = if checked { theme.accent } else { theme.hover };
    ui.painter().rect_filled(square, 5.0, fill);
    if checked {
        let at = |x: f32, y: f32| square.min + vec2(x, y) * 18.0;
        let stroke = egui::Stroke::new(2.0, theme.on_accent);
        ui.painter().line(vec![at(0.25, 0.52), at(0.43, 0.7), at(0.76, 0.32)], stroke);
    }
    ui.painter().galley(pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0), galley, theme.text);
    response
}

/// Two buttons that share the width. Returns which one was clicked.
pub fn button_pair(ui: &mut Ui, texts: [&str; 2], enabled: [bool; 2]) -> Option<usize> {
    let gap = ui.spacing().item_spacing.x;
    let size = vec2((ui.available_width() - gap) / 2.0, BUTTON);
    let mut clicked = None;
    ui.horizontal(|ui| {
        for i in 0..2 {
            let button = Button::new(texts[i]).truncate();
            let response = ui.add_enabled_ui(enabled[i], |ui| ui.add_sized(size, button)).inner;
            if response.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

pub fn title(text: &str) -> RichText {
    RichText::new(text).font(bold(13.5))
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

/// Icon with its name below it.
pub fn labeled_icon_button(ui: &mut Ui, theme: &Theme, icon: Icon, text: &str, tip: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, tip));
    let (fill, color) = match (selected, response.hovered()) {
        (true, _) => (theme.accent, theme.on_accent),
        (false, true) => (theme.hover, theme.text),
        (false, false) => (Color32::TRANSPARENT, theme.weak),
    };
    ui.painter().rect_filled(rect, RADIUS, fill);
    let square = egui::Rect::from_center_size(rect.center() - vec2(0.0, 8.0), vec2(20.0, 20.0));
    icon.paint_centered(ui.painter(), square, 20.0, color);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(11.0), color);
    ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, rect.bottom() - 19.0), galley, color);
    response.on_hover_text(tip)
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

pub fn number<N: Numeric>(ui: &mut Ui, label: &str, value: &mut N, speed: f64, range: RangeInclusive<N>) -> bool {
    row(ui, label, |ui| {
        let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
        let decimals = if N::INTEGRAL { 0 } else { 3 };
        let field = DragValue::new(value).speed(speed).range(range).max_decimals(decimals);
        let response = ui.add_sized(size, field);
        name(ui, &response, label);
        response.changed()
    })
}

/// Full-width text field. `label` is only read by screen readers.
pub fn text_field(ui: &mut Ui, label: &str, text: &mut String, hint: &str) -> Response {
    let response = ui.scope(|ui| {
        let accent = ui.visuals().hyperlink_color;
        ui.visuals_mut().selection.stroke.color = accent;
        let margin = egui::Margin::symmetric(8, 6);
        ui.add(TextEdit::singleline(text).hint_text(hint).margin(margin).desired_width(f32::INFINITY))
    });
    let response = response.inner;
    name(ui, &response, label);
    response
}

/// Gives a control its accessible name without changing anything else.
pub fn name(ui: &Ui, response: &Response, label: &str) {
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label));
}

/// Three number fields with colored axis marks.
pub fn vector(ui: &mut Ui, label: &str, value: &mut Vec3, speed: f64, range: RangeInclusive<f32>) -> bool {
    let fields = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding.x = 4.0;
        let size = vec2(((ui.available_width() - 8.0) / 3.0).floor(), ui.spacing().interact_size.y);
        let mut changed = false;
        for axis in 0..3 {
            let field = DragValue::new(&mut value[axis]).speed(speed).range(range.clone()).max_decimals(3);
            // Long numbers are cut off, or they would push the panel wider.
            let (cell, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(axis).max_rect(cell));
            ui.set_clip_rect(ui.clip_rect().intersect(cell.expand(1.0)));
            let response = ui.add_sized(size, field);
            name(&ui, &response, &format!("{label} {}", ["X", "Y", "Z"][axis]));
            let mark = egui::Rect::from_min_size(response.rect.min, vec2(3.0, response.rect.height()));
            ui.painter().rect_filled(mark.shrink2(vec2(0.0, 7.0)).translate(vec2(3.0, 0.0)), 1.5, AXIS_COLORS[axis]);
            changed |= response.changed();
        }
        changed
    };
    // Narrow panels have no room for numbers next to the label.
    if ui.available_width() < LABEL_WIDTH + 130.0 {
        ui.label(RichText::new(label).weak());
        ui.horizontal(fields).inner
    } else {
        row(ui, label, fields)
    }
}

pub const AXIS_COLORS: [Color32; 3] =
    [Color32::from_rgb(235, 87, 87), Color32::from_rgb(96, 190, 96), Color32::from_rgb(78, 140, 240)];

/// Tabs that share the full width.
pub fn tabs<T: Copy + PartialEq>(ui: &mut Ui, theme: &Theme, current: &mut T, items: &[(T, &str)]) {
    egui::Frame::new().fill(theme.field).corner_radius(RADIUS + 1).inner_margin(3).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 22.0;
        ui.spacing_mut().button_padding.y = 1.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let width = (ui.available_width() - 3.0 * (items.len() as f32 - 1.0)) / items.len() as f32;
            for &(value, label) in items {
                let selected = *current == value;
                let fill = if selected { theme.hover } else { Color32::TRANSPARENT };
                let text = RichText::new(label).color(if selected { theme.text } else { theme.weak });
                if ui.add(Button::selectable(selected, text).fill(fill).min_size(vec2(width, 22.0))).clicked() {
                    *current = value;
                }
            }
        });
    });
}
