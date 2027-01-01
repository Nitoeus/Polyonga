//! Commands for linked copies.

use crate::editor::Editor;
use polyonga_core::{ObjectId, Session};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkAction {
    /// Makes a copy that changes together with the original.
    Duplicate,
    /// Selects everything that changes together with the selection.
    SelectAll,
    /// Lets the selection go its own way.
    Unlink,
}

/// Objects that change together with the selection, without repetitions.
pub fn linked(session: &Session) -> Vec<ObjectId> {
    let doc = session.doc();
    let mut out: Vec<ObjectId> = Vec::new();
    for &id in &session.selection {
        // One of many selected copies already stands for all.
        if !out.contains(&id) {
            out.extend(doc.linked_with(id));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn run(ed: &mut Editor, session: &mut Session, action: LinkAction) -> Result<(), String> {
    match action {
        LinkAction::Duplicate => crate::repeat::duplicate(ed, session, true)?,
        LinkAction::SelectAll => {
            let ids = linked(session);
            if !ids.is_empty() {
                session.selection = ids;
            }
        }
        LinkAction::Unlink => {
            let ids = session.selection.clone();
            session.edit(|doc| doc.unlink(&ids))?;
        }
    }
    Ok(())
}
