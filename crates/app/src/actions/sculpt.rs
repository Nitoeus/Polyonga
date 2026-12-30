//! Commands for shaping with brushes.

use crate::editor::Editor;
use crate::sculpt::Sculpt;
use crate::workspace::Workspace;
use polyonga_core::Session;
use polyonga_core::geometry::Brush;

type Result = std::result::Result<(), String>;

pub(super) fn toggle(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.sculpt.take().is_some() { Ok(()) } else { start(ed, session) }
}

fn start(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.sculpt.is_some() {
        return Ok(());
    }
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    if session.doc().is_locked(id) {
        return Err("the object is locked".into());
    }
    let had_settings = session.doc().plain_mesh(id).is_none();
    let sculpt = Sculpt::start(session, id, &mut ed.evaluator)?;
    ed.enter(Workspace::Model);
    ed.mesh_edit = None;
    ed.placing = None;
    ed.measured.clear();
    ed.sculpt = Some(sculpt);
    if had_settings {
        let text = ed.i18n().t("sculpt.converted");
        ed.toasts.info(text);
    }
    Ok(())
}

pub(super) fn take_brush(ed: &mut Editor, session: &mut Session, brush: Brush) -> Result {
    start(ed, session)?;
    if let Some(sculpt) = &mut ed.sculpt {
        sculpt.brush = brush;
    }
    Ok(())
}

/// Covers the object with even faces of the chosen size.
pub(super) fn remesh(ed: &mut Editor, session: &mut Session) -> Result {
    start(ed, session)?;
    let Some(sculpt) = &ed.sculpt else { return Ok(()) };
    session.edit(|doc| doc.remesh(sculpt.id, sculpt.detail))
}
