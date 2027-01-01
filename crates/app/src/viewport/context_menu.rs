//! Menu of the right mouse button: what fits to the thing under the pointer.

use super::selecting::{click_target, hit};
use super::{View, mesh_input};
use crate::actions::Action;
use crate::commands::Command;
use crate::editor::{Editor, Tool};
use crate::mesh_edit::Element;
use crate::panels::menus::{command, commands, item, named};
use crate::panels::{choices, look_menu, mesh_tools, shown_key};
use crate::placing::shape_part;
use crate::widgets::title;
use crate::workspace::Workspace;
use eframe::egui::{Popup, Pos2, Response, SetOpenCommand, Ui};
use polyonga_core::Session;
use polyonga_core::geometry::Shape;

/// Selects what is under the pointer, unless it already belongs to the selection.
pub fn aim(view: &View, pos: Pos2, ed: &mut Editor, session: &mut Session) {
    let is_busy = ed.sculpt.is_some() || ed.painting.is_some() || ed.workspace.has_bones();
    if is_busy || ed.is_placing() || ed.tool == Tool::Measure {
        return;
    }
    if ed.mesh_edit.is_some() {
        let picked = mesh_input::hovered(view, pos, ed, session);
        if let (Some(edit), Some(picked)) = (&mut ed.mesh_edit, picked)
            && !edit.has(picked)
        {
            edit.pick(Some(picked), false);
            edit.adjust = None;
        }
        return;
    }
    match hit(view, pos, ed, session) {
        Some(hit) => {
            let target = click_target(hit.id, ed, session);
            if !session.selection.contains(&target) {
                session.select(target, false);
            }
        }
        None => session.selection.clear(),
    }
}

/// Opens the menu at the pointer when `is_asked`, and shows it until something is chosen.
pub fn show(response: &Response, is_asked: bool, ed: &mut Editor, session: &Session) {
    let change = if is_asked {
        Some(SetOpenCommand::Bool(true))
    } else {
        (response.clicked() || response.drag_started()).then_some(SetOpenCommand::Bool(false))
    };
    Popup::context_menu(response).open_memory(change).show(|ui| {
        ui.set_min_width(210.0);
        content(ui, ed, session);
    });
}

fn content(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    if ed.sculpt.is_some() {
        short(ui, ed, session, &["sculpt.inflate", "sculpt.flatten", "sculpt.smooth", "sculpt.pinch", "sculpt.grab"]);
        done(ui, ed, Action::ToggleSculpt);
    } else if ed.painting.is_some() {
        short(ui, ed, session, &["painting.brush", "painting.fill", "painting.smooth", "painting.erase"]);
        done(ui, ed, Action::TogglePainting);
    } else if ed.workspace == Workspace::Rig {
        short(ui, ed, session, &["rig.joints", "rig.pose", "rig.weights"]);
        ui.add_space(6.0);
        short(ui, ed, session, &["rig.reset_bone", "rig.mirror_pose", "rig.reset"]);
        done(ui, ed, Action::Enter(Workspace::Model));
    } else if ed.workspace == Workspace::Animate {
        short(ui, ed, session, &["anim.key", "anim.play"]);
        ui.add_space(6.0);
        short(ui, ed, session, &["rig.reset_bone", "rig.mirror_pose", "rig.reset"]);
        done(ui, ed, Action::Enter(Workspace::Model));
    } else if ed.mesh_edit.is_some() {
        edited(ui, ed, session);
    } else if session.selection.is_empty() {
        nothing(ui, ed, session);
    } else {
        objects(ui, ed, session);
    }
}

/// Commands without the key that some names add in brackets, because it has its own place.
fn short(ui: &mut Ui, ed: &mut Editor, session: &Session, ids: &[&str]) {
    for id in ids {
        named(ui, ed, session, id, Command::get(id).name(ed.i18n()));
    }
}

fn done(ui: &mut Ui, ed: &mut Editor, action: Action) {
    ui.add_space(6.0);
    item(ui, ed, ed.i18n().t("mesh.done"), None, true, action);
}

fn edited(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let i18n = ed.i18n();
    let Some(edit) = &ed.mesh_edit else { return };
    if edit.is_cutting() {
        command(ui, ed, session, "mesh.knife_cut");
        item(ui, ed, i18n.t("action.cancel"), None, true, Action::Deselect);
        return;
    }
    let (element, has_selection) = (edit.element, !edit.is_empty());
    let kind = match element {
        Element::Vertex => "mesh.vertex",
        Element::Edge => "mesh.edge",
        Element::Face => "mesh.face",
    };
    ui.label(title(Command::get(kind).name(i18n)));
    let [main, more] = mesh_tools(element);
    let list = |ui: &mut Ui, ed: &mut Editor, ids: &[&'static str]| {
        for id in ids {
            let name = i18n.t(shown_key(ed, id));
            named(ui, ed, session, id, name);
        }
    };
    list(ui, ed, main);
    ui.menu_button(i18n.t("mesh.more"), |ui| list(ui, ed, more));
    ui.add_space(6.0);
    let others = ["mesh.vertex", "mesh.edge", "mesh.face"].into_iter().filter(|id| *id != kind);
    short(ui, ed, session, &others.collect::<Vec<_>>());
    ui.add_space(6.0);
    ui.menu_button(i18n.t("mesh.choose"), |ui| {
        commands(ui, ed, session, choices(element));
        ui.add_space(6.0);
        command(ui, ed, session, "action.select_all");
    });
    let delete = Command::get("action.delete");
    item(ui, ed, i18n.t(delete.id), delete.shortcut.as_ref(), has_selection, Action::Delete);
    done(ui, ed, Action::ToggleMeshEdit);
}

fn objects(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, doc) = (ed.i18n(), session.doc());
    let selection = &session.selection;
    let first = doc.get(selection[0]);
    let heading = match first {
        Some(object) if selection.len() == 1 => object.name.clone(),
        _ => format!("{} {}", selection.len(), i18n.t("prop.selected")),
    };
    ui.label(title(&heading));
    let is_ready = |ed: &Editor, id: &str| Command::get(id).needs.missing(ed, session).is_none();
    if is_ready(ed, "action.edit_mesh") {
        commands(ui, ed, session, &[&["action.edit_mesh", "action.hole", "mesh.measured_cut", "action.sculpt"]]);
        ui.add_space(6.0);
    }
    if is_ready(ed, "boolean.subtract") {
        commands(ui, ed, session, &[&["boolean.subtract", "boolean.union", "boolean.intersect"]]);
        ui.add_space(6.0);
    }
    commands(ui, ed, session, &[&["action.duplicate", "action.copy", "action.paste", "action.delete"]]);
    ui.add_space(6.0);
    commands(ui, ed, session, &[&["action.duplicate_linked", "action.repeat", "action.scatter", "action.along"]]);
    if is_ready(ed, "action.edit_row") {
        command(ui, ed, session, "action.edit_row");
    }
    if is_ready(ed, "action.unlink") {
        commands(ui, ed, session, &[&["action.select_linked", "action.unlink"]]);
    }
    ui.add_space(6.0);
    commands(ui, ed, session, &[&["action.drop", "view.frame", "view.alone", "action.save_part"]]);
    let has_group = selection.iter().any(|&id| doc.get(id).is_some_and(|o| o.is_group()));
    if has_group {
        command(ui, ed, session, "action.ungroup");
    }
    if selection.len() > 1 {
        command(ui, ed, session, "action.group");
        ui.menu_button(i18n.t("align.title"), |ui| {
            let groups: [&[&str]; 3] = [
                &["align.x_start", "align.x_middle", "align.x_end", "align.x_spread"],
                &["align.y_start", "align.y_middle", "align.y_end", "align.y_spread"],
                &["align.z_start", "align.z_middle", "align.z_end", "align.z_spread"],
            ];
            commands(ui, ed, session, &groups);
        });
    }
    ui.menu_button(i18n.t("action.flip"), |ui| {
        for (id, key) in [("action.flip_x", "axis.x"), ("action.flip_y", "axis.y"), ("action.flip_z", "axis.z")] {
            named(ui, ed, session, id, i18n.t(key));
        }
    });
    if is_ready(ed, "look.make_flat") {
        ui.menu_button(i18n.t("look.title"), |ui| {
            commands(ui, ed, session, &[&["look.make_flat", "look.make_smooth"]]);
            ui.add_space(6.0);
            look_menu(ui, ed, session);
        });
    }
}

fn nothing(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let i18n = ed.i18n();
    ui.menu_button(i18n.t("menu.add_shape"), |ui| {
        let color = session.doc().palette.get(ed.active_swatch(session)).name.clone();
        for shape in Shape::all() {
            let name = i18n.sub("shape", shape.kind());
            item(ui, ed, name, None, true, Action::Place(shape_part(shape, i18n, &color)));
        }
    });
    ui.add_space(6.0);
    commands(ui, ed, session, &[&["action.paste", "action.select_all"], &["action.undo", "action.redo"]]);
    ui.add_space(6.0);
    commands(ui, ed, session, &[&["view.frame", "view.reference"]]);
    if ed.alone.is_some() {
        command(ui, ed, session, "view.alone");
    }
    ui.menu_button(i18n.t("menu.view"), |ui| {
        let views: &[&str] = &["view.front", "view.back", "view.left", "view.right", "view.top", "view.corner"];
        commands(ui, ed, session, &[views, &["view.orthographic"]]);
    });
    command(ui, ed, session, "action.help");
}
