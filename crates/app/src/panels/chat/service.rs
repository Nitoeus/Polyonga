//! The card that shows which AI answers and whether it can.

use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::{RADIUS, bold};
use eframe::egui::{
    Align2, FontId, Popup, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetText, pos2, vec2,
};

const HEIGHT: f32 = 46.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ready,
    Working,
    NeedsKey,
    NeedsModel,
}

/// Shows the card, which opens the list of all services.
pub fn card(ui: &mut Ui, ed: &mut Editor, status: Status, width: f32) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let current = ed.settings.ai.current();
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::click());
    let left = rect.left() + 38.0;
    let room = (rect.right() - 28.0 - left).max(0.0);
    let name = eframe::egui::RichText::new(&current.name).font(bold(13.5)).color(theme.text);
    let wrap = Some(eframe::egui::TextWrapMode::Truncate);
    let name = WidgetText::from(name).into_galley(ui, wrap, room, FontId::proportional(13.5));

    let fill = if response.hovered() { theme.hover } else { theme.card };
    let (painter, middle) = (ui.painter(), rect.center().y);
    painter.rect(rect, RADIUS + 2, fill, Stroke::new(1.0, theme.card_edge), StrokeKind::Inside);
    let square = |x: f32| Rect::from_center_size(pos2(x, middle), vec2(18.0, 18.0));
    Icon::Sparkle.paint_centered(painter, square(rect.left() + 20.0), 18.0, theme.accent);
    Icon::Down.paint_centered(painter, square(rect.right() - 16.0), 13.0, theme.weak);
    painter.galley(pos2(left, middle - 8.0 - name.size().y / 2.0), name, theme.text);
    let (color, text) = match status {
        Status::Ready => (theme.good, "chat.ready"),
        Status::Working => (theme.accent, "chat.working"),
        Status::NeedsKey => (theme.weak, "chat.needs_key"),
        Status::NeedsModel => (theme.weak, "chat.needs_model"),
    };
    painter.circle_filled(pos2(left + 3.0, middle + 10.0), 3.0, color);
    let at = pos2(left + 11.0, middle + 10.0);
    painter.text(at, Align2::LEFT_CENTER, i18n.t(text), FontId::proportional(11.5), color);

    let enabled = ui.is_enabled();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, i18n.t("settings.provider"));
        info.current_text_value = Some(current.name.clone());
        info
    });
    Popup::menu(&response).width(width).show(|ui| {
        for provider in ed.settings.ai.all() {
            if ui.selectable_label(provider.id == current.id, &provider.name).clicked() {
                ed.settings.ai.provider = provider.id;
                ui.close();
            }
        }
    });
}
