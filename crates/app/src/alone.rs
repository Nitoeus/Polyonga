//! Showing only what is worked on. The project itself does not change.

use crate::editor::Editor;
use polyonga_core::{Document, ObjectId, Session};
use std::collections::HashSet;
use std::sync::Arc;

/// Objects that are out of sight. New ones are shown, unless they only follow a linked copy.
pub type Hidden = Arc<HashSet<ObjectId>>;

/// The shape that a hole or another operand belongs to, because it shows nothing alone.
fn body(doc: &Document, mut id: ObjectId) -> ObjectId {
    while let Some(parent) = doc.get(id).and_then(|o| o.parent)
        && doc.get(parent).is_some_and(|p| p.boolean_operands().any(|o| o == id))
    {
        id = parent;
    }
    id
}

/// Hides everything except the selection, or shows everything again.
pub fn toggle(ed: &mut Editor, session: &Session) -> Result<(), String> {
    if ed.alone.take().is_some() {
        return Ok(());
    }
    if session.selection.is_empty() {
        return Err("select something first".into());
    }
    let doc = session.doc();
    let bodies: Vec<_> = session.selection.iter().map(|&id| body(doc, id)).collect();
    let shown = doc.subtrees(&bodies);
    let hidden = doc.objects().iter().map(|o| o.id).filter(|id| !shown.contains(id));
    ed.alone = Some(Arc::new(hidden.collect()));
    ed.frame(session);
    Ok(())
}

impl Editor {
    /// Forgets objects that are gone, and hides new parts of linked copies that are out of
    /// sight. Undo brings deleted ones back in sight.
    pub(crate) fn sync_alone(&mut self, doc: &Document) {
        let last = std::mem::replace(&mut self.last_object, doc.objects().last().map(|o| o.id));
        let Some(hidden) = &mut self.alone else { return };
        let is_gone = |id: &ObjectId| doc.get(*id).is_none();
        let new: Vec<ObjectId> = doc.objects().iter().rev().map(|o| o.id).take_while(|id| Some(*id) > last).collect();
        let follows = |id: ObjectId| {
            let mut above = std::iter::successors(doc.get(id), |o| o.parent.and_then(|p| doc.get(p)));
            above.find(|o| o.link.is_some() && hidden.contains(&o.id)).is_some_and(|copy| {
                // Someone works inside of this one.
                !doc.subtree(copy.id).iter().any(|id| !hidden.contains(id) && !new.contains(id))
            })
        };
        let added: Vec<ObjectId> = new.iter().copied().filter(|&id| follows(id)).collect();
        // Only a new list draws the scene again.
        if !added.is_empty() || hidden.iter().any(is_gone) {
            *hidden = Arc::new(hidden.iter().copied().filter(|id| !is_gone(id)).chain(added).collect());
        }
    }

    /// Topmost group above an object that is not out of sight, or the object itself.
    pub fn seen_root(&self, doc: &Document, mut id: ObjectId) -> ObjectId {
        while let Some(parent) = doc.get(id).and_then(|o| o.parent).filter(|&p| !self.is_out_of_sight(p)) {
            id = parent;
        }
        id
    }

    pub fn is_out_of_sight(&self, id: ObjectId) -> bool {
        self.alone.as_ref().is_some_and(|hidden| hidden.contains(&id))
    }
}
