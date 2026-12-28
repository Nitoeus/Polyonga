//! Choosing the AI of the chat and connecting other AI programs.

mod assistant;
mod programs;

use super::buttons;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::theme::{RADIUS, Theme, bold};
use assistant::Assistant;
use eframe::egui::{
    FontId, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use polyonga_ai::connect::{self, Program};
use programs::Programs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiTab {
    Assistant,
    Programs,
}

pub struct AiDialog {
    tab: AiTab,
    assistant: Assistant,
    programs: Programs,
}

impl AiDialog {
    pub fn new(tab: AiTab) -> Self {
        Self::with_programs(tab, connect::find())
    }

    pub fn with_programs(tab: AiTab, programs: Vec<Program>) -> Self {
        Self { tab, assistant: Assistant::default(), programs: Programs::new(programs) }
    }

    /// Names of the programs that can use Polyonga.
    pub fn connected(&self) -> Vec<&'static str> {
        self.programs.connected()
    }

    /// Returns false when the dialog was closed.
    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor) -> bool {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.heading(i18n.t("settings.ai_title"));
        ui.label(RichText::new(i18n.t("settings.ai_question")).weak());
        ui.horizontal(|ui| {
            let gap = 8.0;
            ui.spacing_mut().item_spacing.x = gap;
            let width = ((ui.available_width() - gap) / 2.0).floor();
            for (tab, icon, name, detail) in [
                (AiTab::Programs, Icon::Plug, "settings.own_program", "settings.own_program_hint"),
                (AiTab::Assistant, Icon::Chat, "settings.in_app", "settings.in_app_hint"),
            ] {
                if way(ui, &theme, width, icon, [i18n.t(name), i18n.t(detail)], self.tab == tab) {
                    self.tab = tab;
                }
            }
        });
        ui.add_space(2.0);
        let height = (ui.ctx().content_rect().height() - 300.0).clamp(120.0, 460.0);
        let area = ScrollArea::vertical().id_salt(self.tab as u8).max_height(height).min_scrolled_height(height);
        area.show(ui, |ui| match self.tab {
            AiTab::Assistant => self.assistant.show(ui, ed),
            AiTab::Programs => self.programs.show(ui, ed),
        });
        ed.connected = self.connected();
        buttons(ui, &theme, i18n.t("action.close"), &[]).is_none()
    }
}

/// One of the ways to use an AI. Returns whether it was clicked.
fn way(ui: &mut Ui, theme: &Theme, width: f32, icon: Icon, texts: [&str; 2], is_selected: bool) -> bool {
    const PADDING: f32 = 11.0;
    let [name, detail] = texts;
    let room = width - 2.0 * PADDING;
    let title = ui.painter().layout(name.to_owned(), bold(13.5), theme.text, room - 22.0);
    let detail = ui.painter().layout(detail.to_owned(), FontId::proportional(11.5), theme.weak, room);
    // Two lines each, so that both cards have the same height.
    let below = title.size().y.max(18.0) + 4.0;
    let height = 2.0 * PADDING + below + detail.size().y.max(32.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_selected, name));

    let (fill, edge) = match (is_selected, response.hovered()) {
        (true, _) => (theme.card.lerp_to_gamma(theme.accent, 0.16), theme.card.lerp_to_gamma(theme.accent, 0.45)),
        (false, true) => (theme.hover, theme.card_edge),
        (false, false) => (theme.card, theme.card_edge),
    };
    let painter = ui.painter();
    painter.rect(rect, RADIUS + 2, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    let at = rect.min + Vec2::splat(PADDING);
    let place = Rect::from_center_size(at + vec2(8.0, 9.0), Vec2::splat(16.0));
    icon.paint_centered(painter, place, 16.0, if is_selected { theme.accent } else { theme.weak });
    painter.galley(at + vec2(24.0, 0.0), title, theme.text);
    painter.galley(pos2(at.x, at.y + below), detail, theme.weak);
    response.clicked()
}
