use super::mesh_panel::{done_bar, symmetry_tabs};
use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::widgets::{about_tool, card, number, percent, title, wide_button};
use eframe::egui::{RichText, Ui};

pub fn show(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if done_bar(ui, ed, "sculpt.title") {
        ed.act(Action::ToggleSculpt);
    }
    let Some(sculpt) = &mut ed.sculpt else { return };
    let info = format!("{} {}", i18n.number(sculpt.triangles()), i18n.t("check.triangles"));
    ui.label(RichText::new(info).small().weak());
    card(ui, &theme, |ui| {
        let brush = Command::get(&format!("sculpt.{}", sculpt.brush.kind()));
        about_tool(ui, &theme, brush.id, brush.icon, brush.name(i18n), brush.about(i18n));
        number(ui, i18n.t("sculpt.radius"), &mut sculpt.radius, 0.01, 0.001..=100.0);
        percent(ui, i18n.t("sculpt.strength"), &mut sculpt.strength, 1);
    });
    let mut axis = sculpt.symmetry.map(|plane| plane.axis);
    card(ui, &theme, |ui| symmetry_tabs(ui, i18n, &theme, &mut axis));
    if axis != sculpt.symmetry.map(|plane| plane.axis) {
        sculpt.set_symmetry(axis);
    }
    let mut remesh = false;
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("sculpt.detail")));
        if sculpt.is_coarse() {
            ui.label(RichText::new(i18n.t("sculpt.coarse")).small().color(theme.danger));
        }
        number(ui, i18n.t("sculpt.length"), &mut sculpt.detail, 0.001, 0.001..=100.0);
        remesh = wide_button(ui, i18n.t("sculpt.remesh")).clicked();
        let guess =
            format!("{} {} {}", i18n.t("sculpt.about"), i18n.number(sculpt.estimate()), i18n.t("check.triangles"));
        ui.label(RichText::new(guess).small().weak());
    });
    if remesh {
        ed.act(Action::Remesh);
    }
}
