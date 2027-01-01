//! Settings of the tool that puts copies along a line.

use crate::actions::Action;
use crate::along::{AlongAction, cancel, finish};
use crate::commands::Command;
use crate::editor::Editor;
use crate::widgets::{about_tool, button_pair, caption, card, check, tint_button, typed_size_slider, wide_button};
use eframe::egui::{RichText, Ui, vec2};
use polyonga_core::Session;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(mut tool) = ed.along.take() else { return };
    let command = Command::get(if tool.is_old_row() { "action.edit_row" } else { "action.along" });

    let (mut is_done, mut is_cancelled, mut wanted) = (false, false, None);
    let mut how = tool.how;
    card(ui, &theme, |ui| {
        about_tool(ui, &theme, "action.along", command.icon, command.name(i18n), command.about(i18n));
        ui.add_space(4.0);
        if !tool.is_old_row() {
            let names: Vec<_> =
                tool.sources.iter().filter_map(|&id| session.doc().get(id)).map(|o| o.name.as_str()).collect();
            ui.label(RichText::new(format!("{}: {}", i18n.t("scatter.what"), names.join(", "))).small().weak());
        }
        if tool.has_copies() {
            let (length, count) = tool.sums();
            ui.label(RichText::new(format!("{count} {} \u{b7} {length:.2} m", i18n.t("along.copies"))).weak());
        } else {
            let next = if tool.points.is_empty() { "along.first" } else { "along.next" };
            ui.label(RichText::new(i18n.t(next)).color(theme.accent));
        }
        ui.add_space(4.0);
        let shown = tool.spacing();
        let mut spacing = shown;
        typed_size_slider(ui, i18n.t("along.spacing"), &mut spacing, tool.spacings());
        if spacing != shown {
            how.spacing = spacing / tool.scale();
        }
        check(ui, &theme, &mut how.turns, i18n.t("along.turns"));
        check(ui, &theme, &mut how.is_round, i18n.t("along.round"));
        if tool.has_copies() {
            check(ui, &theme, &mut tool.adds, i18n.t("along.adds"));
        }
        let actions = [AlongAction::Turn, AlongAction::Remove];
        let texts = [i18n.t("along.quarter"), i18n.t("along.back")];
        wanted = button_pair(ui, texts, [true, !tool.points.is_empty()]).map(|i| actions[i]);
        ui.add_space(4.0);
        caption(ui, i18n.t("scatter.linked"));
        if tool.has_copies() {
            let size = vec2(ui.available_width(), 32.0);
            is_done = ui.add_sized(size, tint_button(&theme, i18n.t("scatter.apply"))).clicked();
        }
        is_cancelled = wide_button(ui, i18n.t("action.cancel")).clicked();
    });
    // Everything from pressing the slider until it is let go is one step to take back.
    let goes_on = ui.input(|i| {
        let pointer = &i.pointer;
        !pointer.primary_pressed() && (pointer.primary_down() || pointer.primary_released())
    });
    if !goes_on {
        tool.end_sliding();
    }
    let result = if tool.how != how { tool.change(how, session, i18n) } else { Ok(()) };
    ed.along = Some(tool);
    ed.report(result);
    if let Some(action) = wanted {
        ed.act(Action::Along(action));
    }
    if is_done {
        finish(ed, session);
    } else if is_cancelled {
        cancel(ed, session);
    }
}
