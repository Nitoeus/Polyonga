//! Other AI programs that can use Polyonga through MCP.

use crate::editor::Editor;
use crate::widgets::{card, check, fold, title, wide_button};
use eframe::egui::{Align, Button, Layout, RichText, Ui, vec2};
use polyonga_ai::connect::{self, Program, State};

pub struct Programs {
    /// The state is read from the files only when something may have changed.
    items: Vec<(Program, Result<State, String>)>,
    /// Known programs that are not on this computer.
    missing: Vec<&'static str>,
    shows_missing: bool,
}

impl Programs {
    pub fn new(programs: Vec<Program>) -> Self {
        let items = programs.into_iter().map(|p| {
            let state = p.state();
            (p, state)
        });
        let (missing, items): (Vec<_>, Vec<_>) = items.partition(|(_, state)| *state == Ok(State::NotInstalled));
        Self { items, missing: missing.into_iter().map(|(p, _)| p.name).collect(), shows_missing: false }
    }

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        card(ui, &theme, |ui| {
            check(ui, &theme, &mut ed.settings.live, i18n.t("settings.live"));
            ui.label(RichText::new(i18n.t("settings.live_hint")).small().weak());
        });
        card(ui, &theme, |ui| {
            for (program, state) in &mut self.items {
                let mut result = None;
                ui.horizontal(|ui| {
                    ui.label(program.name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let button = |ui: &mut Ui, key: &str| {
                            let response = ui.add(Button::new(i18n.t(key)).min_size(vec2(96.0, 0.0)));
                            // Several buttons have the same text, so the name says which one this is.
                            crate::widgets::name(ui, &response, &format!("{}: {}", program.name, i18n.t(key)));
                            response.clicked()
                        };
                        match state {
                            Ok(State::On) => {
                                if button(ui, "settings.disconnect") {
                                    result = Some(program.disconnect());
                                }
                                ui.label(RichText::new(i18n.t("settings.connected")).color(theme.good));
                            }
                            Ok(State::Off | State::Elsewhere | State::NotInstalled) => {
                                if button(ui, "settings.connect") {
                                    result = Some(program.connect());
                                }
                                if *state == Ok(State::Elsewhere) {
                                    ui.label(RichText::new(i18n.t("settings.elsewhere")).weak());
                                }
                            }
                            Err(_) => {
                                ui.label(RichText::new(i18n.t("settings.unreadable")).color(theme.danger));
                            }
                        }
                    });
                });
                if let Err(e) = state {
                    ui.label(RichText::new(i18n.error(e)).small().weak());
                }
                if let Some(result) = result {
                    if ed.report(result).is_some() {
                        ed.toasts.info(i18n.t("settings.restart_program"));
                    }
                    *state = program.state();
                }
            }
            if !self.missing.is_empty() {
                let text = format!("{} ({})", i18n.t("settings.not_installed"), self.missing.len());
                if fold(ui, &theme, &text, self.shows_missing).clicked() {
                    self.shows_missing = !self.shows_missing;
                }
                if self.shows_missing {
                    ui.label(RichText::new(self.missing.join(" · ")).weak());
                }
            }
        });
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("settings.other_program")));
            ui.label(RichText::new(i18n.t("settings.other_program_hint")).small().weak());
            if wide_button(ui, i18n.t("settings.copy_entry")).clicked()
                && let Some(text) = ed.report(connect::snippet())
            {
                ui.ctx().copy_text(text);
                ed.toasts.info(i18n.t("settings.copied"));
            }
        });
    }
}
