//! Buttons that explain themselves: a picture, the name, one sentence and the key.

use super::caption;
use crate::icons::{Icon, picture};
use crate::theme::{RADIUS, Theme, bold};
use eframe::egui::{
    Color32, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, text::LayoutJob, vec2,
};

const PADDING: f32 = 8.0;

/// What a card shows. `id` chooses the picture; the icon stands in where there is none.
pub struct ToolCard<'a> {
    pub id: &'a str,
    pub icon: Icon,
    pub name: &'a str,
    pub about: &'a str,
    pub key: Option<String>,
    /// Marks the tool that is in use.
    pub is_on: bool,
}

fn paint_picture(ui: &Ui, theme: &Theme, id: &str, icon: Icon, rect: Rect, opacity: f32) {
    if !picture(id, ui.painter(), rect, theme, opacity) {
        icon.paint_centered(ui.painter(), rect, rect.width() * 0.62, theme.accent.gamma_multiply(opacity));
    }
}

/// Button over the full width, as high as its text needs. Narrow panels show the sentence only
/// below the pointer, or a few cards would fill them.
pub fn tool_card(ui: &mut Ui, theme: &Theme, card: &ToolCard<'_>) -> Response {
    let enabled = ui.is_enabled();
    let opacity = if enabled { 1.0 } else { 0.45 };
    let width = ui.available_width();
    let is_narrow = width < 200.0;
    let side = if is_narrow { 30.0 } else { 40.0 };
    let left = PADDING + side + 10.0;
    let room = (width - left - PADDING).max(40.0);
    let text = |text: &str, font: FontId, color: Color32, room: f32| {
        ui.painter().layout_job(LayoutJob::simple(text.to_owned(), font, color.gamma_multiply(opacity), room))
    };
    let key = card.key.as_ref().map(|key| text(key, bold(11.0), theme.weak, f32::INFINITY));
    let key_room = key.as_ref().map_or(0.0, |k| k.size().x + 16.0);
    let name = text(card.name, bold(13.5), theme.text, (room - key_room).max(40.0));
    let about = text(if is_narrow { "" } else { card.about }, FontId::proportional(11.5), theme.weak, room);
    let height = if is_narrow { name.size().y } else { name.size().y + 2.0 + about.size().y };

    let (rect, response) = ui.allocate_exact_size(vec2(width, height.max(side) + PADDING * 2.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, card.is_on, card.name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let is_hovered = response.hovered() && enabled;
    let fill = if is_hovered { theme.hover } else { theme.field };
    let edge = match (card.is_on, is_hovered) {
        (true, _) => theme.accent,
        (_, true) => theme.accent.gamma_multiply(0.6),
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect(rect, RADIUS, fill, Stroke::new(if card.is_on { 1.5 } else { 1.0 }, edge), StrokeKind::Inside);
    let square = Rect::from_center_size(pos2(rect.left() + PADDING + side / 2.0, rect.center().y), vec2(side, side));
    paint_picture(ui, theme, card.id, card.icon, square, opacity);
    let top = rect.center().y - height / 2.0;
    let below = top + name.size().y + 2.0;
    ui.painter().galley(pos2(rect.left() + left, top), name, theme.text);
    ui.painter().galley(pos2(rect.left() + left, below), about, theme.weak);
    if let Some(key) = key {
        let size = key.size() + vec2(10.0, 3.0);
        let cap = Rect::from_min_size(pos2(rect.right() - PADDING - size.x, top), size);
        ui.painter().rect_filled(cap, 4.0, theme.raised);
        ui.painter().galley(cap.min + vec2(5.0, 1.5), key, theme.weak);
    }
    if is_narrow && enabled { response.on_hover_text(card.about) } else { response }
}

/// The same picture with name and sentence, for what is active right now.
pub fn about_tool(ui: &mut Ui, theme: &Theme, id: &str, icon: Icon, name: &str, about: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        paint_picture(ui, theme, id, icon, rect, 1.0);
        ui.label(super::title(name));
    });
    caption(ui, about);
}
