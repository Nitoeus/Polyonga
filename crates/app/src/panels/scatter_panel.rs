//! Settings of the tool that spreads copies over a surface.

use crate::commands::Command;
use crate::editor::Editor;
use crate::scatter::{cancel, finish};
use crate::widgets::{about_tool, caption, card, check, percent, slider, tint_button, wide_button};
use eframe::egui::{RichText, Ui, vec2};
use polyonga_core::Session;
use polyonga_core::scatter::MOST_COPIES;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(mut tool) = ed.scatter.take() else { return };
    let command = Command::get("action.scatter");
    let (mut is_done, mut is_cancelled) = (false, false);
    let before = tool.how;
    card(ui, &theme, |ui| {
        about_tool(ui, &theme, command.id, command.icon, command.name(i18n), command.about(i18n));
        ui.add_space(4.0);
        let names: Vec<_> =
            tool.sources.iter().filter_map(|&id| session.doc().get(id)).map(|o| o.name.as_str()).collect();
        ui.label(RichText::new(format!("{}: {}", i18n.t("scatter.what"), names.join(", "))).small().weak());
        if !tool.has_copies() {
            ui.label(RichText::new(i18n.t("scatter.click")).color(theme.accent));
        }
        ui.add_space(4.0);
        let how = &mut tool.how;
        slider(ui, i18n.t("scatter.count"), &mut how.count, 1..=MOST_COPIES);
        percent(ui, i18n.t("scatter.variation"), &mut how.variation, 0);
        how.variation = how.variation.min(0.9);
        check(ui, &theme, &mut how.turns, i18n.t("scatter.turns"));
        check(ui, &theme, &mut how.leans, i18n.t("scatter.leans"));
        if wide_button(ui, i18n.t("scatter.again")).clicked() {
            how.seed = how.seed.wrapping_add(1);
        }
        ui.add_space(4.0);
        caption(ui, i18n.t("scatter.linked"));
        if tool.has_copies() {
            let size = vec2(ui.available_width(), 32.0);
            is_done = ui.add_sized(size, tint_button(&theme, i18n.t("scatter.apply"))).clicked();
        }
        is_cancelled = wide_button(ui, i18n.t("action.cancel")).clicked();
    });
    let result = if tool.has_copies() && tool.how != before { tool.make(ed, session, i18n) } else { Ok(()) };
    ed.scatter = Some(tool);
    ed.report(result);
    if is_done {
        finish(ed, session);
    } else if is_cancelled {
        cancel(ed, session);
    }
}
