//! Choosing the AI of the chat and connecting other AI programs.

mod assistant;
mod programs;

use super::buttons;
use crate::editor::Editor;
use crate::widgets::tabs;
use assistant::Assistant;
pub use assistant::picker;
use eframe::egui::{ScrollArea, Ui};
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

    /// Returns false when the dialog was closed.
    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor) -> bool {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.heading(i18n.t("settings.ai"));
        ui.add_space(4.0);
        let names = [(AiTab::Assistant, i18n.t("chat.title")), (AiTab::Programs, i18n.t("settings.programs"))];
        tabs(ui, &theme, &mut self.tab, &names);
        ui.add_space(4.0);
        let height = (ui.ctx().content_rect().height() - 220.0).min(500.0);
        ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| match self.tab {
            AiTab::Assistant => self.assistant.show(ui, ed),
            AiTab::Programs => self.programs.show(ui, ed),
        });
        buttons(ui, &theme, i18n.t("action.close"), &[]).is_none()
    }
}
