//! What Escape does.

use crate::editor::Editor;
use crate::workspace::Workspace;
use polyonga_core::Session;

/// Leaves the innermost mode first.
pub(super) fn run(ed: &mut Editor, session: &mut Session) {
    if ed.placing.take().is_some() || !std::mem::take(&mut ed.measured).is_empty() {
        return;
    }
    if ed.sculpt.take().is_some() || ed.painting.take().is_some() || ed.baking.take().is_some() {
        return;
    }
    if ed.workspace == Workspace::Animate {
        let is_busy = ed.animating.is_playing || !ed.animating.keys.is_empty();
        ed.animating.stop();
        ed.animating.keys.clear();
        if is_busy {
            return;
        }
    }
    if ed.workspace.has_bones() && ed.rigging.bone.is_some() {
        ed.rigging.leave_bone();
        return;
    }
    match &mut ed.mesh_edit {
        Some(edit) if edit.knife.is_some() => edit.knife = None,
        Some(edit) if !edit.is_empty() => edit.clear(),
        Some(_) => ed.mesh_edit = None,
        None => session.selection.clear(),
    }
}
