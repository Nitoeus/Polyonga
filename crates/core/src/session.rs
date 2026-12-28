use crate::document::Document;
use crate::object::ObjectId;
use std::path::PathBuf;

const UNDO_LIMIT: usize = 200;

#[derive(Clone)]
struct Snapshot {
    doc: Document,
    revision: u64,
}

/// An open project with undo history and selection. The editor and the AI tools both
/// change the document through [`Session::edit`].
#[derive(Default)]
pub struct Session {
    doc: Document,
    revision: u64,
    last_revision: u64,
    saved_revision: u64,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    in_gesture: bool,
    gesture_saved: bool,
    pub selection: Vec<ObjectId>,
    pub path: Option<PathBuf>,
}

impl Session {
    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Changes with every edit, undo and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    /// Replaces the project and clears the history.
    pub fn open(&mut self, doc: Document, path: Option<PathBuf>) {
        let revision = self.last_revision + 1;
        *self = Self { doc, revision, last_revision: revision, saved_revision: revision, path, ..Self::default() };
    }

    /// Runs an edit as one undo step. When it fails, nothing changes.
    pub fn edit<T>(&mut self, f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        let mut doc = self.doc.clone();
        let out = f(&mut doc)?;
        if doc == self.doc {
            return Ok(out);
        }
        if !(self.in_gesture && self.gesture_saved) {
            self.undo.push(Snapshot { doc: self.doc.clone(), revision: self.revision });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.gesture_saved = self.in_gesture;
        }
        self.redo.clear();
        self.last_revision += 1;
        self.revision = self.last_revision;
        self.doc = doc;
        self.clean_selection();
        Ok(out)
    }

    /// Changes the result of the last edit without adding an undo step.
    pub fn amend<T>(&mut self, f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        let mut doc = self.doc.clone();
        let out = f(&mut doc)?;
        if doc != self.doc {
            self.redo.clear();
            self.last_revision += 1;
            self.revision = self.last_revision;
            self.doc = doc;
            self.clean_selection();
        }
        Ok(out)
    }

    /// While active, all edits collapse into one undo step (dragging a gizmo or slider).
    pub fn set_gesture(&mut self, active: bool) {
        if active != self.in_gesture {
            self.in_gesture = active;
            self.gesture_saved = false;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.pop() else { return false };
        let current = self.replace(snapshot);
        self.redo.push(current);
        true
    }

    /// Whether the project can go back to the state with this [`revision`](Self::revision).
    pub fn can_undo_to(&self, revision: u64) -> bool {
        self.undo.iter().any(|s| s.revision == revision)
    }

    /// Undoes everything since a revision, one step after the other, so that it can be redone.
    pub fn undo_to(&mut self, revision: u64) -> bool {
        let can_undo = self.can_undo_to(revision);
        while can_undo && self.revision != revision && self.undo() {}
        can_undo
    }

    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.redo.pop() else { return false };
        let current = self.replace(snapshot);
        self.undo.push(current);
        true
    }

    fn replace(&mut self, snapshot: Snapshot) -> Snapshot {
        self.gesture_saved = false;
        let doc = std::mem::replace(&mut self.doc, snapshot.doc);
        let revision = std::mem::replace(&mut self.revision, snapshot.revision);
        self.clean_selection();
        Snapshot { doc, revision }
    }

    fn clean_selection(&mut self) {
        let doc = &self.doc;
        self.selection.retain(|&id| doc.get(id).is_some());
    }

    pub fn select(&mut self, id: ObjectId, extend: bool) {
        if !extend {
            self.selection = vec![id];
        } else if let Some(i) = self.selection.iter().position(|&s| s == id) {
            self.selection.remove(i);
        } else {
            self.selection.push(id);
        }
    }
}
