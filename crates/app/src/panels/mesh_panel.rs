use super::arrange;
use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::mesh_edit::Element;
use crate::theme::{Theme, bold};
use crate::widgets::{card, check, delete_button, number, tabs, tile, tint_button, title, wide_button};
use eframe::egui::{Align, Label, Layout, RichText, Ui, vec2};
use polyonga_core::Session;
use polyonga_core::geometry::Axis;

/// Space between two tools.
const GAP: f32 = 4.0;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(edit) = &ed.mesh_edit else { return };
    let Some(mesh) = edit.mesh(session.doc()) else { return };
    let (id, element, is_cutting) = (edit.id, edit.element, edit.knife.is_some());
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
    if is_cutting {
        knife(ui, ed, session);
        return;
    }
    if session.doc().get(id).is_some_and(|o| !o.modifiers.is_empty()) {
        ui.label(RichText::new(i18n.t("mesh.below_modifiers")).small().weak());
    }
    card(ui, &theme, |ui| {
        for (i, (group, ids)) in tools(element).iter().enumerate() {
            if i > 0 {
                ui.add_space(2.0);
            }
            ui.label(title(i18n.t(group)));
            tiles(ui, ed, session, ids, element);
        }
        ui.add_space(4.0);
        if ui.add_enabled_ui(selected, |ui| delete_button(ui, &theme, i18n.t("action.delete"))).inner.clicked() {
            ed.act(Action::Delete);
        }
        if element == Element::Edge {
            ui.label(RichText::new(i18n.t("mesh.hint")).small().weak());
        }
    });
    last_step(ui, ed, session);
    symmetry(ui, ed, session);
    if let Some(edit) = &mut ed.mesh_edit {
        card(ui, &theme, |ui| {
            check(ui, &theme, &mut edit.is_soft, i18n.t("mesh.soft"));
            if edit.is_soft {
                number(ui, i18n.t("param.radius"), &mut edit.radius, 0.01, 0.01..=100.0);
            }
        });
    }
    if Command::get("align.x_start").needs.missing(ed, session).is_none() {
        arrange::show(ui, ed, session);
    }
}

/// Tools by what they are for.
fn tools(element: Element) -> &'static [(&'static str, &'static [&'static str])] {
    match element {
        Element::Vertex => {
            &[("mesh.group_form", &["mesh.bevel", "mesh.merge"]), ("mesh.group_cut", &["mesh.connect", "mesh.knife"])]
        }
        Element::Edge => &[
            ("mesh.group_form", &["mesh.extrude", "mesh.bevel", "mesh.bridge", "mesh.fill"]),
            ("mesh.group_cut", &["mesh.loop_cut", "mesh.knife"]),
            ("mesh.group_edge", &["mesh.sharp", "mesh.select_loop"]),
        ],
        Element::Face => &[
            (
                "mesh.group_form",
                &["mesh.extrude", "mesh.inset", "mesh.inset_together", "mesh.bevel", "mesh.bridge", "mesh.flip"],
            ),
            ("mesh.group_cut", &["mesh.subdivide", "mesh.knife"]),
        ],
    }
}

/// Tools with icon and name, three in a row where there is room.
fn tiles(ui: &mut Ui, ed: &mut Editor, session: &Session, ids: &[&str], element: Element) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let columns = ((ui.available_width() + GAP) / (72.0 + GAP)).floor().clamp(2.0, 3.0);
    let size = vec2(((ui.available_width() - GAP * (columns - 1.0)) / columns).floor(), 52.0);
    for line in ids.chunks(columns as usize) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for id in line {
                let command = Command::get(id);
                let is_corner = element == Element::Vertex && command.id == "mesh.bevel";
                let text = i18n.t(if is_corner { "mesh.cut_corner" } else { command.id });
                let missing = command.needs.missing(ed, session);
                let add = |ui: &mut Ui| tile(ui, &theme, command.icon, [text, text], false, size);
                let mut response = ui.add_enabled_ui(missing.is_none(), add).inner;
                if let Some(reason) = missing {
                    response = response.on_disabled_hover_text(i18n.t(reason));
                }
                if response.clicked() {
                    ed.act((command.action)(ed, session));
                }
            }
        });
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
        ui.label(title(i18n.t("mesh.knife")));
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
        if let Some((key, value, range)) = adjust.value() {
            changed |= number(ui, i18n.t(key), value, 0.01, range);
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
