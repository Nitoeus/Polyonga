//! Commands that copy the look of a shape to others.

use super::objects::shapes;
use crate::editor::Editor;
use polyonga_core::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookAction {
    Copy,
    /// Colors and edges.
    Paste,
    /// The same and modifiers.
    PasteAll,
}

pub(super) fn run(ed: &mut Editor, session: &mut Session, action: LookAction) -> Result<(), String> {
    let ids = shapes(session)?;
    if action == LookAction::Copy {
        ed.look = Some(session.doc().look(ids[0])?);
        return Ok(());
    }
    let look = ed.look.as_ref().ok_or("copy the look of a shape first")?;
    session.edit(|doc| doc.set_look(&ids, look, action == LookAction::PasteAll))
}
