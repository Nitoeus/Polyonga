use super::section::extra;
use super::tool_cards::{cards, mesh_tools};
use super::{arrange, choose_panel, cut_panel};
use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::mesh_edit::Element;
use crate::theme::{Theme, bold};
use crate::widgets::{
    about_tool, caption, card, check, delete_button, number, slider, tabs, tile, tint_button, title, wide_button,
};
use eframe::egui::{Align, Label, Layout, RichText, Ui, vec2};
use polyonga_core::Session;
use polyonga_core::geometry::Axis;

/// Space between two tools.
const GAP: f32 = 4.0;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(edit) = &ed.mesh_edit else { return };
    let Some(mesh) = edit.mesh(session.doc()) else { return };
    let (id, element) = (edit.id, edit.element);
    let (has_knife, has_cut) = (edit.knife.is_some(), edit.cut.is_some());
    let selected = !edit.is_empty();
    let info =
        format!("{} {} · {} {}", mesh.positions.len(), i18n.t("mesh.verts"), mesh.faces.len(), i18n.t("mesh.faces"));

    // At the top, where a long list of tools cannot push it out of sight.
    if done_bar(ui, ed, "mesh.title") {
        ed.act(Action::ToggleMeshEdit);
    }

    ui.label(RichText::new(info).small().weak());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let size = vec2((ui.available_width() - GAP * 2.0) / 3.0, 48.0);
        for (value, id) in Element::ALL.into_iter().zip(["mesh.vertex", "mesh.edge", "mesh.face"]) {
            let command = Command::get(id);
            let texts = [command.name(i18n), i18n.t(id)];
            if tile(ui, &theme, command.icon, texts, element == value, size).clicked() {
                ed.act(Action::SetElement(value));
            }
        }
    });
    if has_knife {
        knife(ui, ed, session);
        return;
    }
    if has_cut {
        cut_panel::show(ui, ed, session);
        return;
    }
    if session.doc().get(id).is_some_and(|o| !o.modifiers.is_empty()) {
        ui.label(RichText::new(i18n.t("mesh.below_modifiers")).small().weak());
    }
    let copies = session.doc().linked_with(id).len();
    if copies > 1 {
        let text = format!("{} {}", copies - 1, i18n.t("link.edited"));
        ui.label(RichText::new(text).small().color(theme.accent));
    }
    // Close to the top, because it is what the arrow in the view belongs to.
    last_step(ui, ed, session);
    card(ui, &theme, |ui| {
        if !selected {
            let need = match element {
                Element::Vertex => "need.points",
                Element::Edge => "need.edges",
                Element::Face => "need.faces",
            };
            ui.label(RichText::new(i18n.t(need)).color(theme.accent));
        }
        let [main, more] = mesh_tools(element);
        cards(ui, ed, session, main);
        if extra(ui, ed, "mesh.more") {
            cards(ui, ed, session, more);
        }
        if ui.add_enabled_ui(selected, |ui| delete_button(ui, &theme, i18n.t("action.delete"))).inner.clicked() {
            ed.act(Action::Delete);
        }
    });
    choose_panel::show(ui, ed, session, element);
    symmetry(ui, ed, session);
    if let Some(edit) = &mut ed.mesh_edit {
        card(ui, &theme, |ui| {
            check(ui, &theme, &mut edit.is_soft, i18n.t("mesh.soft"));
            caption(ui, i18n.t("tip.mesh.soft"));
            if edit.is_soft {
                number(ui, i18n.t("param.radius"), &mut edit.radius, 0.01, 0.01..=100.0);
            }
        });
    }
    if Command::get("align.x_start").needs.missing(ed, session).is_none() {
        arrange::show(ui, ed, session);
    }
}

/// Name of an edit mode and the button that ends it.
pub(super) fn done_bar(ui: &mut Ui, ed: &Editor, name: &str) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let mut is_done = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            is_done = ui.add(tint_button(&theme, i18n.t("mesh.done"))).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(i18n.t(name)).font(bold(15.0))).truncate());
            });
        });
    });
    is_done
}

pub(super) fn symmetry_tabs(ui: &mut Ui, i18n: I18n, theme: &Theme, axis: &mut Option<Axis>) {
    ui.label(title(i18n.t("mesh.symmetry")));
    caption(ui, i18n.t("tip.mesh.symmetry"));
    let names = [(None, i18n.t("mesh.symmetry_off")), (Some(Axis::X), "X"), (Some(Axis::Y), "Y"), (Some(Axis::Z), "Z")];
    tabs(ui, theme, axis, &names);
}

fn symmetry(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(edit) = &mut ed.mesh_edit else { return };
    let current = edit.symmetry.map(|plane| plane.axis);
    let twins = edit.mesh(session.doc()).map_or(&[][..], |mesh| edit.twins(mesh));
    let alone = twins.iter().filter(|t| t.is_none()).count();
    card(ui, &theme, |ui| {
        let mut axis = current;
        symmetry_tabs(ui, i18n, &theme, &mut axis);

        if axis != current {
            ed.act(Action::Symmetry(axis));
        }
        if current.is_none() {
            return;
        }
        if alone > 0 {
            let text = format!("{alone} {}", i18n.t("mesh.symmetry_alone"));
            ui.label(RichText::new(text).small().color(theme.danger));
        }
        if wide_button(ui, i18n.t("mesh.mirror_half")).on_hover_text(i18n.t("mesh.mirror_half_tip")).clicked() {
            ed.act(Action::MirrorHalf);
        }
    });
}

fn knife(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let cut = Command::get("mesh.knife_cut");
    let is_ready = cut.needs.missing(ed, session).is_none();
    card(ui, &theme, |ui| {
        let knife = Command::get("mesh.knife");
        about_tool(ui, &theme, knife.id, knife.icon, knife.name(i18n), knife.about(i18n));
        ui.label(RichText::new(i18n.t("mesh.knife_hint")).small().weak());
        if ed.mesh_edit.as_ref().is_some_and(|e| e.symmetry.is_some()) {
            ui.label(RichText::new(i18n.t("mesh.knife_one_side")).small().weak());
        }
        ui.add_enabled_ui(is_ready, |ui| {
            let size = vec2(ui.available_width(), 32.0);
            if ui.add_sized(size, tint_button(&theme, i18n.t("mesh.knife_cut"))).clicked() {
                ed.act(Action::FinishKnife);
            }
        });
        if wide_button(ui, i18n.t("action.cancel")).clicked() {
            ed.act(Action::ToggleKnife);
        }
    });
}

/// Amounts of the last operation, which can still be changed.
fn last_step(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(edit) = &mut ed.mesh_edit else { return };
    let Some(adjust) = &mut edit.adjust else { return };
    let mut changed = false;
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("mesh.last")));
        caption(ui, i18n.t("tip.mesh.last"));
        let is_part = adjust.is_part();
        if let Some((key, value, range)) = adjust.value() {
            if is_part {
                let mut percent = (*value * 100.0).round();
                changed |= slider(ui, i18n.t(key), &mut percent, range.start() * 100.0..=range.end() * 100.0);
                *value = percent / 100.0;
            } else {
                changed |= number(ui, i18n.t(key), value, 0.01, range);
            }
        }
        if let Some((rounds, range)) = adjust.rounds() {
            changed |= number(ui, i18n.t("param.rounds"), rounds, 0.05, range);
        }
    });
    if changed {
        let result = edit.readjust(session);
        ed.report(result);
    }
}
