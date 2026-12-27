use super::ai::{AiDialog, AiTab};
use super::{Dialog, buttons};
use crate::editor::Editor;
use crate::updater::Updater;
use crate::widgets::{card, check, number, row, tabs, title, wide_button};
use eframe::egui::{self, RichText, Ui};
use polyonga_core::Lang;
pub fn show(ui: &mut Ui, ed: &mut Editor, updater: &mut Updater) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.heading(i18n.t("action.settings"));
    ui.add_space(4.0);
    let height = ui.ctx().content_rect().height() - 170.0;
    egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
        let s = &mut ed.settings;
        card(ui, &theme, |ui| {
            row(ui, i18n.t("settings.language"), |ui| {
                tabs(ui, &theme, &mut s.lang, &[(Lang::En, "English"), (Lang::Tr, "Türkçe")]);
            });
            row(ui, i18n.t("settings.theme"), |ui| {
                let themes = [(true, i18n.t("settings.dark")), (false, i18n.t("settings.light"))];
                tabs(ui, &theme, &mut s.dark, &themes);
            });
        });
        card(ui, &theme, |ui| {
            check(ui, &theme, &mut s.snap, title(i18n.t("tool.snap")));
            number(ui, i18n.t("settings.grid"), &mut s.grid, 0.01, 0.01..=10.0);
            number(ui, i18n.t("settings.angle"), &mut s.angle, 0.5, 1.0..=90.0);
        });
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("settings.ai")));
            ui.label(RichText::new(i18n.t("settings.ai_hint")).small().weak());
            if wide_button(ui, i18n.t("settings.ai_open")).clicked() {
                ed.dialog = Some(Dialog::Ai(Box::new(AiDialog::new(AiTab::Assistant))));
            }
        });
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("settings.updates")));
            check(ui, &theme, &mut ed.settings.check_updates, i18n.t("settings.check_updates"));
            updater.settings_row(ui, ed);
        });
    });
    buttons(ui, &theme, i18n.t("action.close"), &[]).is_none()
}
