use crate::document::Document;
use crate::history::{History, Snapshot};
use crate::object::ObjectId;
use std::path::PathBuf;

/// An open project with undo history and selection. The editor and the AI tools both
/// change the document through [`Session::edit`].
#[derive(Default)]
pub struct Session {
    doc: Document,
    revision: u64,
    last_revision: u64,
    saved_revision: u64,
    undo: History,
    redo: History,
    in_gesture: bool,
    gesture_saved: bool,
    project: u64,
    pub selection: Vec<ObjectId>,
    pub path: Option<PathBuf>,
}

/// Brings an edited project in order.
fn settle(doc: &mut Document, before: &Document) -> Result<(), String> {
    doc.sync_texts(before)?;
    doc.sync_morphs(before);
    doc.sync_links(before)?;
    doc.sync_shapes(before)?;
    doc.check_change(before)
}

impl Session {
    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Changes with every edit, undo and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes when another project is opened.
    pub fn project(&self) -> u64 {
        self.project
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
        *self = Self {
            doc,
            revision,
            last_revision: revision,
            saved_revision: revision,
            project: self.project + 1,
            path,
            ..Self::default()
        };
    }

    /// Runs an edit as one undo step. When it fails, nothing changes.
    pub fn edit<T>(&mut self, f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        let mut doc = self.doc.clone();
        let out = f(&mut doc)?;
        if doc == self.doc {
            return Ok(out);
        }
        settle(&mut doc, &self.doc)?;
        self.accept(doc);
        Ok(out)
    }

    /// Like [`Self::edit`], but always with an undo step of its own, also during a gesture.
    pub fn edit_apart<T>(&mut self, f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        self.gesture_saved = false;
        let out = self.edit(f);
        self.gesture_saved = false;
        out
    }

    /// Runs several edits as one undo step, in a project of their own that is brought in order
    /// after each of them. When one fails, nothing changes.
    pub fn edit_in_steps<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> {
        let mut steps = Self::default();
        steps.open(self.doc.clone(), None);
        let out = f(&mut steps)?;
        if steps.doc != self.doc {
            self.accept(steps.doc);
        }
        Ok(out)
    }

    /// Adds an undo step for a changed project that is in order.
    fn accept(&mut self, doc: Document) {
        if !(self.in_gesture && self.gesture_saved) {
            self.undo.push(Snapshot { doc: self.doc.clone(), revision: self.revision });
            self.gesture_saved = self.in_gesture;
        }
        self.redo.clear();
        self.last_revision += 1;
        self.revision = self.last_revision;
        self.doc = doc;
        self.clean_selection();
    }

    /// Changes the result of the last edit without adding an undo step.
    pub fn amend<T>(&mut self, f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        let base = self.doc.clone();
        self.remake(&base, f)
    }

    /// Like [`Self::amend`], but begins with the project as it was before the last edit.
    pub fn remake<T>(
        &mut self,
        base: &Document,
        f: impl FnOnce(&mut Document) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut doc = base.clone();
        let out = f(&mut doc)?;
        if doc != self.doc {
            settle(&mut doc, base)?;
            self.redo.clear();
            self.last_revision += 1;
            self.revision = self.last_revision;
            self.doc = doc;
            self.clean_selection();
        }
        Ok(out)
    }

    /// Shows objects at rest again whose shape key was edited. Nothing is lost by that, so what
    /// was undone can still be redone.
    pub fn leave_morphs(&mut self) {
        if self.doc.edited_morph().is_some() {
            self.doc.leave_morphs();
            self.last_revision += 1;
            self.revision = self.last_revision;
        }
    }

    /// While active, all edits collapse into one undo step (dragging a gizmo or slider).
    pub fn set_gesture(&mut self, active: bool) {
        if active != self.in_gesture {
            self.in_gesture = active;
            self.gesture_saved = false;
        }
    }

    pub fn is_in_gesture(&self) -> bool {
        self.in_gesture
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
        self.undo.contains(revision)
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
