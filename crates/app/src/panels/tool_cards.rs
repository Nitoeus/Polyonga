//! Commands as cards with a picture, one sentence and the key.

use crate::commands::Command;
use crate::editor::Editor;
use crate::mesh_edit::Element;
use crate::widgets::{ToolCard, tool_card};
use eframe::egui::Ui;
use polyonga_core::Session;

/// Tools for points, edges or faces: the common ones, and those that are needed rarely.
pub fn mesh_tools(element: Element) -> [&'static [&'static str]; 2] {
    match element {
        Element::Vertex => {
            [&["mesh.bevel", "mesh.connect", "mesh.merge", "mesh.measured_cut"], &["mesh.knife", "mesh.fill"]]
        }
        Element::Edge => [
            &["mesh.extrude", "mesh.bevel", "mesh.slide", "mesh.loop_cut", "mesh.measured_cut"],
            &["mesh.knife", "mesh.bridge", "mesh.fill", "mesh.select_loop", "mesh.sharp"],
        ],
        Element::Face => [
            &["mesh.extrude", "mesh.inset", "mesh.bevel", "mesh.measured_cut"],
            &["mesh.subdivide", "mesh.inset_together", "mesh.knife", "mesh.bridge", "mesh.flip"],
        ],
    }
}

/// Key of the name, the sentence and the picture. Rounding a point cuts a corner off.
pub fn shown_key(ed: &Editor, id: &'static str) -> &'static str {
    let is_point = ed.mesh_edit.as_ref().is_some_and(|e| e.element == Element::Vertex);
    if is_point && id == "mesh.bevel" { "mesh.cut_corner" } else { id }
}

pub fn cards(ui: &mut Ui, ed: &mut Editor, session: &Session, ids: &[&str]) {
    ui.spacing_mut().item_spacing.y = 5.0;
    for id in ids {
        let shown = shown_key(ed, Command::get(id).id);
        command_card(ui, ed, session, id, shown);
    }
}

/// Runs a command under the name, picture and sentence of `shown`.
pub fn command_card(ui: &mut Ui, ed: &mut Editor, session: &Session, id: &str, shown: &str) {
    choice_card(ui, ed, session, [id, shown], false);
}

/// The same for one of several tools, of which one is in use.
pub fn choice_card(ui: &mut Ui, ed: &mut Editor, session: &Session, [id, shown]: [&str; 2], is_on: bool) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let command = Command::get(id);
    let missing = command.needs.missing(ed, session);
    let card = ToolCard {
        id: shown,
        icon: command.icon,
        name: i18n.t(shown).split(" (").next().unwrap_or_default(),
        about: i18n.tip(shown).unwrap_or_default(),
        key: command.shortcut.map(|s| ui.ctx().format_shortcut(&s)),
        is_on,
    };
    let mut response = ui.add_enabled_ui(missing.is_none(), |ui| tool_card(ui, &theme, &card)).inner;
    if let Some(reason) = missing {
        response = response.on_disabled_hover_text(i18n.t(reason));
    }
    if response.clicked() {
        ed.act((command.action)(ed, session));
    }
}
