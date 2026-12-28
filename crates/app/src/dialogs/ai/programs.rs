//! Other AI programs that can use Polyonga through MCP.

use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::{accent_button, card, check, divider, fold, icon_row, name, title};
use eframe::egui::{Align, Button, Layout, RichText, Sense, Ui, vec2};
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

    pub fn connected(&self) -> Vec<&'static str> {
        self.items.iter().filter(|(_, state)| *state == Ok(State::On)).map(|(p, _)| p.name).collect()
    }

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        card(ui, &theme, |ui| self.list(ui, ed));
        icon_row(ui, Icon::Info, theme.weak, RichText::new(i18n.t("settings.restart_hint")).weak());
        ui.add_space(2.0);
        card(ui, &theme, |ui| {
            check(ui, &theme, &mut ed.settings.live, i18n.t("settings.live"));
            ui.label(RichText::new(i18n.t("settings.live_hint")).small().weak());
        });
        card(ui, &theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(title(i18n.t("settings.other_program")));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(i18n.t("settings.copy_entry")).clicked()
                        && let Some(text) = ed.report(connect::snippet())
                    {
                        ui.ctx().copy_text(text);
                        ed.toasts.info(i18n.t("settings.copied"));
                    }
                });
            });
            ui.label(RichText::new(i18n.t("settings.other_program_hint")).small().weak());
        });
    }

    fn list(&mut self, ui: &mut Ui, ed: &mut Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        for (index, (program, state)) in self.items.iter_mut().enumerate() {
            if index > 0 {
                divider(ui, &theme);
            }
            row(ui, ed, program, state);
        }
        if self.missing.is_empty() {
            return;
        }
        if !self.items.is_empty() {
            divider(ui, &theme);
        }
        let text = i18n.t("settings.missing").replace("{count}", &self.missing.len().to_string());
        if fold(ui, &theme, &text, self.shows_missing).clicked() {
            self.shows_missing = !self.shows_missing;
        }
        if self.shows_missing {
            ui.label(RichText::new(self.missing.join(" · ")).weak());
        }
    }
}

fn row(ui: &mut Ui, ed: &mut Editor, program: &Program, state: &mut Result<State, String>) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let (color, detail) = match state {
        Ok(State::On) => (theme.good, "settings.connected"),
        Ok(State::Elsewhere) => (theme.weak, "settings.elsewhere"),
        Ok(State::Off | State::NotInstalled) => (theme.weak, "settings.found"),
        Err(_) => (theme.danger, "settings.unreadable"),
    };
    let mut result = None;
    let size = vec2(ui.available_width(), 38.0);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
        Icon::Terminal.paint_centered(ui.painter(), rect, 18.0, theme.weak);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(title(program.name));
            ui.label(RichText::new(i18n.t(detail)).small().color(color));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_on = *state == Ok(State::On);
            let (button, key) = match state {
                Ok(State::On) => (Button::new(i18n.t("settings.disconnect")), "settings.disconnect"),
                Ok(_) => (accent_button(&theme, i18n.t("settings.connect")), "settings.connect"),
                Err(_) => return,
            };
            let button = ui.add(button.min_size(vec2(0.0, 28.0)));
            // Several buttons have the same text, so the name says which one this is.
            name(ui, &button, &format!("{}: {}", program.name, i18n.t(key)));
            if button.clicked() {
                result = Some(if is_on { program.disconnect() } else { program.connect() });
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
