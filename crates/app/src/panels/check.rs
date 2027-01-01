use super::section::heading;
use crate::actions::Action;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::widgets::{button_pair, card, icon_row};
use eframe::egui::{RichText, Ui};
use polyonga_core::geometry::check::Report;
use polyonga_core::{ObjectId, Session};

/// Tells whether the model is ready for a game engine. Only one line when it is, so that the
/// panel stays short.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, id: ObjectId) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mesh = ed.evaluator.shown(session.doc(), id, None);
    let report = ed.check.of(&mesh, ui.input(|i| i.pointer.any_down()));
    let triangles = count(i18n, "check.triangle", report.triangles);
    if report.is_clean() {
        let text = format!("{}, {triangles}, {}", i18n.t("check.clean"), i18n.t("check.closed"));
        icon_row(ui, Icon::Check, theme.good, RichText::new(text));
    } else {
        card(ui, &theme, |ui| problems(ui, ed, &report, &triangles));
    }
}

fn problems(ui: &mut Ui, ed: &mut Editor, report: &Report, triangles: &str) {
    if !heading(ui, ed, "prop.check") {
        return;
    }
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let text = format!("{}, {triangles}", count(i18n, "check.problem", report.problems()));
    icon_row(ui, Icon::Info, theme.danger, RichText::new(text));
    let list = [
        ("check.hole", report.holes),
        ("check.flipped", report.flipped_faces.len()),
        ("check.flat", report.degenerate_faces.len()),
        ("check.crowded", report.crowded_edges.len()),
    ];
    let list: Vec<_> = list.into_iter().filter(|(_, n)| *n > 0).map(|(key, n)| count(i18n, key, n)).collect();
    ui.label(RichText::new(list.join(", ")).weak());
    let show = if ed.check.is_shown { "check.hide" } else { "check.show" };
    // Edges with too many faces have no obvious repair.
    let can_repair = report.problems() > report.crowded_edges.len();
    match button_pair(ui, [i18n.t(show), i18n.t("check.repair")], [true, can_repair]) {
        Some(0) => ed.check.is_shown = !ed.check.is_shown,
        Some(_) => ed.act(Action::Repair),
        None => {}
    }
}

/// Number with a noun. English needs another form for more than one.
fn count(i18n: I18n, key: &str, n: usize) -> String {
    let noun = if n == 1 { i18n.t(key) } else { i18n.t(&format!("{key}s")) };
    format!("{n} {noun}")
}
