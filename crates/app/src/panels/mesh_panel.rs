use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::mesh_edit::Element;
use crate::theme::bold;
use crate::widgets::{accent_button, button_pair, card, number, sized_icon_button, title, wide_button};
use eframe::egui::{RichText, Ui, vec2};
use polyonga_core::Session;
use polyonga_core::geometry::MeshOp;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(edit) = &ed.mesh_edit else { return };
    let Some(mesh) = edit.mesh(session.doc()) else { return };
    let element = edit.element;
    let selected = !edit.is_empty();
    let faces: Vec<usize> = edit.faces.iter().copied().collect();
    let verts = edit.touched(mesh);
    let edge = edit.edges.first().copied().filter(|_| edit.edges.len() == 1);
    let info =
        format!("{} {} · {} {}", mesh.positions.len(), i18n.t("mesh.verts"), mesh.faces.len(), i18n.t("mesh.faces"));

    ui.label(RichText::new(i18n.t("mesh.title")).font(bold(15.0)));
    ui.label(RichText::new(info).small().weak());
    ui.horizontal(|ui| {
        let icons = [Icon::Vertex, Icon::Edge, Icon::Face];
        let names = ["mesh.vertex", "mesh.edge", "mesh.face"];
        for ((value, icon), name) in Element::ALL.into_iter().zip(icons).zip(names) {
            if sized_icon_button(ui, &theme, icon, i18n.t(name), element == value, 36.0).clicked() {
                ed.act(Action::SetElement(value));
            }
        }
    });

    let has_faces = !faces.is_empty();
    let can_merge = verts.len() > 1 && element != Element::Face;
    let tools = [
        ("mesh.extrude", has_faces, MeshOp::ExtrudeFaces { faces: faces.clone(), distance: 0.25 }),
        ("mesh.inset", has_faces, MeshOp::InsetFaces { faces: faces.clone(), amount: 0.1 }),
        ("mesh.subdivide", has_faces, MeshOp::SubdivideFaces { faces: faces.clone() }),
        ("mesh.flip", has_faces, MeshOp::FlipFaces { faces }),
        ("mesh.loop_cut", edge.is_some(), MeshOp::LoopCut { edge: edge.unwrap_or_default(), position: 0.5 }),
        ("mesh.merge", can_merge, MeshOp::MergeVerts { verts }),
    ];
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("mesh.tools")));
        for pair in tools.chunks(2) {
            let texts = [i18n.t(pair[0].0), i18n.t(pair[1].0)];
            if let Some(i) = button_pair(ui, texts, [pair[0].1, pair[1].1]) {
                ed.act(Action::Mesh(pair[i].2.clone()));
            }
        }
        if ui.add_enabled_ui(selected, |ui| wide_button(ui, i18n.t("action.delete"))).inner.clicked() {
            ed.act(Action::Delete);
        }
        ui.label(RichText::new(i18n.t("mesh.hint")).small().weak());
    });

    let mut changed = false;
    if let Some(edit) = &mut ed.mesh_edit {
        edit.end_stale_adjust(session);
        if let Some((key, value)) = edit.adjust.as_mut().and_then(|a| a.value()) {
            changed = card(ui, &theme, |ui| {
                ui.label(title(i18n.t("mesh.last")));
                number(ui, i18n.t(key), value, 0.01, -100.0..=100.0)
            });
        }
    }
    if changed && let Some(edit) = &mut ed.mesh_edit {
        let result = edit.readjust(session);
        ed.report(result);
    }
    let size = vec2(ui.available_width(), 32.0);
    if ui.add_sized(size, accent_button(&theme, i18n.t("mesh.done"))).clicked() {
        ed.act(Action::ToggleMeshEdit);
    }
}
