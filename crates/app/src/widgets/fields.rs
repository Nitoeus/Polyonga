use super::{LABEL_WIDTH, row};
use crate::theme::{Theme, bold};
use eframe::egui::style::HandleShape;
use eframe::egui::{
    self, Color32, DragValue, Response, RichText, Role, Sense, Slider, TextEdit, TextStyle, Ui, WidgetInfo,
    emath::Numeric, pos2, vec2,
};
use glam::Vec3;
use polyonga_core::ObjectId;
use std::ops::RangeInclusive;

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

/// A slider with its number, for values between two limits. Narrow panels have the slider
/// below the number.
pub fn slider<N: Numeric>(ui: &mut Ui, label: &str, value: &mut N, range: RangeInclusive<N>) -> bool {
    any_slider(ui, label, value, range, Way::Even)
}

/// The same for sizes, where small ones need as much of the way as large ones.
pub fn size_slider(ui: &mut Ui, label: &str, value: &mut f32, range: RangeInclusive<f32>) -> bool {
    any_slider(ui, label, value, range, Way::Size)
}

/// The same for a size where the beginning of a typed number, such as the 0 of 0.5, must not
/// count yet.
pub fn typed_size_slider(ui: &mut Ui, label: &str, value: &mut f32, range: RangeInclusive<f32>) -> bool {
    any_slider(ui, label, value, range, Way::TypedSize)
}

/// How a slider gets from one limit to the other.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Even,
    Size,
    TypedSize,
}

fn any_slider<N: Numeric>(ui: &mut Ui, label: &str, value: &mut N, range: RangeInclusive<N>, way: Way) -> bool {
    const FIELD: f32 = 56.0;
    let gap = ui.spacing().item_spacing.x;
    let room = ui.available_width() - LABEL_WIDTH - FIELD - gap * 2.0;
    if room >= 50.0 {
        return row(ui, label, |ui| {
            let is_moved = track(ui, label, value, &range, (room, way));
            is_moved | limited(ui, label, value, range, way)
        });
    }
    let is_typed = ui.horizontal(|ui| {
        let width = (ui.available_width() - FIELD - gap).max(20.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, ui.spacing().interact_size.y), Sense::hover());
        let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
        cell.add(egui::Label::new(RichText::new(label).weak()).truncate());
        limited(ui, label, value, range.clone(), way)
    });
    let width = ui.available_width();
    is_typed.inner | track(ui, label, value, &range, (width, way))
}

/// The slider without its number.
fn track<N: Numeric>(
    ui: &mut Ui,
    label: &str,
    value: &mut N,
    range: &RangeInclusive<N>,
    (width, way): (f32, Way),
) -> bool {
    let response = ui.scope(|ui| {
        let accent = ui.visuals().hyperlink_color;
        ui.spacing_mut().slider_width = width;
        ui.spacing_mut().slider_rail_height = 4.0;
        ui.spacing_mut().interact_size.y = 18.0;
        ui.visuals_mut().selection.bg_fill = accent;
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            state.fg_stroke = egui::Stroke::new(2.0, accent);
        }
        let slider = Slider::new(value, range.clone()).logarithmic(way != Way::Even);
        ui.add(slider.show_value(false).handle_shape(HandleShape::Circle))
    });
    name(ui, &response.inner, label);
    response.inner.changed()
}

/// The number of a slider over the rest of the line.
fn limited<N: Numeric>(ui: &mut Ui, label: &str, value: &mut N, range: RangeInclusive<N>, way: Way) -> bool {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let span = range.end().to_f64() - range.start().to_f64();
    // As many decimals as other numbers have, unless the limits are close to each other.
    let speed = if span > 0.2 { (span / 100.0).max(0.01) } else { span / 100.0 };
    let decimals = if N::INTEGRAL { 0 } else { 3 };
    let field = DragValue::new(value).speed(speed).range(range).max_decimals(decimals);
    let response = ui.add_sized(size, field.update_while_editing(way != Way::TypedSize));
    name(ui, &response, label);
    response.changed()
}

/// A part from 0 to 1 as a number with percent.
pub fn percent(ui: &mut Ui, label: &str, part: &mut f32, least: u32) {
    // The slider would put a number beyond its ends back by itself, which nobody asked for.
    let mut percent = ((*part * 100.0).round() as u32).clamp(least, 100);
    if slider(ui, label, &mut percent, least..=100) {
        *part = percent as f32 / 100.0;
    }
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

fn typed_name() -> egui::Id {
    egui::Id::unique("a name is typed")
}

fn complete_names() -> egui::Id {
    egui::Id::unique("names are complete")
}

/// Whether a name was typed that nothing uses yet.
pub fn has_typed_name(ctx: &egui::Context) -> bool {
    let now = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(typed_name())).is_some_and(|pass| now - pass <= 2)
}

/// Lets a name be used as it is, such as for saving, although its field keeps the keyboard.
pub fn end_names(ctx: &egui::Context, are_complete: bool) {
    ctx.data_mut(|d| d.insert_temp(complete_names(), are_complete));
}

/// Full-width field for a name that is only used when it is complete: after Enter or a click
/// somewhere else, but not after Escape. Returns the new name.
pub fn name_field(ui: &mut Ui, label: &str, owner: ObjectId, name: &str) -> Option<String> {
    let id = egui::Id::unique(("name field", owner, name));
    let now = ui.ctx().cumulative_pass_nr();
    // Left from a field that was not shown any more when it lost the focus.
    let typed = ui.data(|d| d.get_temp::<(String, u64)>(id)).filter(|typed| now - typed.1 <= 2);
    let mut text = typed.as_ref().map_or_else(|| name.to_owned(), |typed| typed.0.clone());
    let is_complete = ui.data(|d| d.get_temp(complete_names())).unwrap_or(false);
    if text_field(ui, label, &mut text, "").has_focus() && !is_complete {
        ui.data_mut(|d| {
            if text != name {
                d.insert_temp(typed_name(), now);
            }
            d.insert_temp(id, (text, now));
        });
        return None;
    }
    typed?;
    ui.data_mut(|d| d.remove::<(String, u64)>(id));
    let is_canceled = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let new = text.trim();
    (!is_canceled && !new.is_empty() && new != name).then(|| new.to_owned())
}

/// Full-width field for a few lines of text.
pub fn text_area(ui: &mut Ui, label: &str, text: &mut String, rows: usize) -> Response {
    let response = ui.scope(|ui| {
        let accent = ui.visuals().hyperlink_color;
        ui.visuals_mut().selection.stroke.color = accent;
        let margin = egui::Margin::symmetric(8, 6);
        ui.add(TextEdit::multiline(text).desired_rows(rows).margin(margin).desired_width(f32::INFINITY))
    });
    let response = response.inner;
    name(ui, &response, label);
    response
}

/// Gives a control its accessible name without changing anything else.
pub fn name(ui: &Ui, response: &Response, label: &str) {
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label));
}

/// Names of the axes above the fields of `vector`.
pub fn axis_names(ui: &mut Ui) {
    let is_narrow = ui.available_width() < LABEL_WIDTH + 130.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    let left = if is_narrow { rect.left() } else { rect.left() + LABEL_WIDTH + ui.spacing().item_spacing.x };
    let step = (rect.right() - left + 4.0) / 3.0;
    for (axis, text) in ["X", "Y", "Z"].into_iter().enumerate() {
        let center = pos2(left + step * axis as f32 + (step - 4.0) / 2.0, rect.center().y);
        ui.painter().text(center, egui::Align2::CENTER_CENTER, text, bold(11.0), AXIS_COLORS[axis]);
    }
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
