//! Commands for points, edges and faces.

use crate::editor::{Editor, Tool};
use crate::mesh_edit::{Knife, MeshEdit};
use crate::workspace::Workspace;
use polyonga_core::Session;
use polyonga_core::geometry::MeshOp;
use polyonga_core::geometry::edit::edge_loop;

type Result = std::result::Result<(), String>;

pub(super) fn toggle(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.mesh_edit.take().is_some() {
        return Ok(());
    }
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    ed.enter(Workspace::Model);
    ed.sculpt = None;
    let had_source = session.doc().require(id)?.source.is_some();
    ed.mesh_edit = Some(MeshEdit::start(session, id)?);
    if !had_source && session.doc().require(id)?.source.is_some() {
        let text = ed.i18n().t("mesh.converted");
        ed.toasts.info(text);
    }
    if matches!(ed.tool, Tool::Select | Tool::Paint | Tool::Pick | Tool::Canvas | Tool::Measure) {
        ed.tool = Tool::Move;
    }
    Ok(())
}

pub(super) fn run(ed: &mut Editor, session: &mut Session, op: MeshOp) -> Result {
    let Some(edit) = &mut ed.mesh_edit else { return Ok(()) };
    let marks = matches!(op, MeshOp::MarkEdges { sharp: true, .. });
    edit.run(session, op)?;
    let is_flat = session.doc().get(edit.id).is_some_and(|o| o.smooth == 0.0);
    if marks && is_flat {
        let text = ed.i18n().t("mesh.sharp_flat");
        ed.toasts.info(text);
    }
    Ok(())
}

pub(super) fn select_loop(ed: &mut Editor, session: &Session) {
    if let Some(edit) = &mut ed.mesh_edit
        && let Some(mesh) = edit.mesh(session.doc())
    {
        let found: Vec<_> = edit.edges.iter().flat_map(|&e| edge_loop(mesh, e)).collect();
        edit.edges.extend(found);
    }
}

pub(super) fn toggle_soft(ed: &mut Editor) {
    if let Some(edit) = &mut ed.mesh_edit {
        edit.is_soft = !edit.is_soft;
    }
}

pub(super) fn toggle_knife(ed: &mut Editor, session: &Session) {
    if let Some(edit) = &mut ed.mesh_edit {
        edit.knife = if edit.knife.is_some() { None } else { Some(Knife::new(session.revision())) };
        (edit.adjust, edit.cut) = (None, None);
    }
}

/// Starts to edit the selected shape first, when that did not happen yet.
pub(super) fn toggle_cut(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.mesh_edit.is_none() {
        toggle(ed, session)?;
    }
    if ed.tool == Tool::Measure {
        ed.set_tool(Tool::Move);
    }
    if let Some(edit) = &mut ed.mesh_edit {
        edit.toggle_cut(session);
    }
    Ok(())
}

pub(super) fn finish_knife(ed: &mut Editor, session: &mut Session) -> Result {
    let Some(edit) = &mut ed.mesh_edit else { return Ok(()) };
    let Some(knife) = edit.knife.take() else { return edit.finish_cut(session) };
    edit.run(session, MeshOp::Cut { points: knife.points })
}

pub(super) fn back_to_shape(ed: &mut Editor, session: &mut Session) -> Result {
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    session.edit(|doc| doc.back_to_shape(id))?;
    ed.mesh_edit = None;
    Ok(())
}

pub(super) fn apply_modifiers(ed: &mut Editor, session: &mut Session) -> Result {
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    let evaluated = ed.evaluator.finished(session.doc(), id);
    session.edit(|doc| doc.make_editable(id, &evaluated))?;
    if let Some(edit) = &mut ed.mesh_edit {
        edit.clear();
    }
    Ok(())
}
