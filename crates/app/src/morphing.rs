//! Editing the shape keys of the selected object.

use crate::actions::Action;
use crate::editor::Editor;
use crate::mesh_edit::Element;
use crate::workspace::Workspace;
use polyonga_core::geometry::{Axis, Shape};
use polyonga_core::rig::other_shape;
use polyonga_core::{Document, Morph, ObjectId, Session};

type Result<T = ()> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphAction {
    /// Adds a key and starts to edit it.
    Add,
    /// Lets the tools change one key, by its place in the list.
    Edit(usize),
    /// Shows the object at rest again.
    Finish,
    Remove(usize),
    /// Adds the same key for the other side.
    Mirror(usize),
}

/// What is known about the key that is being edited.
#[derive(Default)]
pub struct Morphing {
    object: Option<ObjectId>,
    /// Revision right after the start, which is not worth an undo step when nothing follows.
    begun: Option<u64>,
}

fn is_edited(doc: &Document, id: ObjectId) -> bool {
    doc.get(id).is_some_and(|o| o.active_morph().is_some())
}

/// The object whose shape key is edited, the selected one first. Linked copies go along.
pub fn edited(session: &Session) -> Option<ObjectId> {
    let doc = session.doc();
    session.selection.iter().copied().find(|&id| is_edited(doc, id)).or_else(|| doc.edited_morph())
}

/// Name for the other side, if the key does not exist there yet.
pub fn free_side(keys: &[Morph], name: &str) -> Option<String> {
    other_shape(name).filter(|other| keys.iter().all(|k| k.name != *other))
}

pub fn run(ed: &mut Editor, session: &mut Session, action: MorphAction) -> Result {
    if action == MorphAction::Finish {
        finish(ed, session);
        return Ok(());
    }
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    if session.doc().is_locked(id) {
        return Err("the object is locked".into());
    }
    let keys = session.doc().require(id)?.morphs().to_vec();
    let name_at = |i: usize| keys.get(i).map(|k| k.name.clone()).ok_or("this shape key does not exist");
    match action {
        MorphAction::Finish => {}
        MorphAction::Add => {
            // Keys with one name move together in clips, so the whole model has to lack it.
            let word = ed.i18n().t("morph.name");
            let taken = session.doc().morph_names(session.doc().root_of(id));
            let mut names = (1..).map(|n| format!("{word} {n}"));
            let name = names.find(|name| !taken.contains_key(name.as_str())).unwrap_or_default();
            let is_mesh = matches!(session.doc().require(id)?.shape, Some(Shape::Mesh(_)));
            session.edit(|doc| {
                doc.add_morph(id, &name)?;
                doc.edit_morph(id, Some(&name))
            })?;
            if !is_mesh {
                let text = ed.i18n().t("mesh.converted");
                ed.toasts.info(text);
            }
            begin(ed, id, None);
        }
        MorphAction::Edit(i) => {
            let name = name_at(i)?;
            finish(ed, session);
            session.edit(|doc| doc.edit_morph(id, Some(&name)))?;
            begin(ed, id, Some(session.revision()));
        }
        MorphAction::Remove(i) => {
            let name = name_at(i)?;
            finish(ed, session);
            session.edit(|doc| doc.delete_morph(id, &name))?;
        }
        MorphAction::Mirror(i) => {
            let name = name_at(i)?;
            let other = free_side(&keys, &name).ok_or("another shape key already has this name")?;
            finish(ed, session);
            session.edit(|doc| doc.mirror_morph(id, &name, &other, Axis::X))?;
        }
    }
    Ok(())
}

/// Starts with the tool for points, which most keys are made with.
fn begin(ed: &mut Editor, id: ObjectId, begun: Option<u64>) {
    ed.enter(Workspace::Model);
    ed.morphing = Morphing { object: Some(id), begun };
    if ed.mesh_edit.is_none() && ed.sculpt.is_none() {
        ed.act(Action::ToggleMeshEdit);
        ed.act(Action::SetElement(Element::Vertex));
    }
}

/// Ends the editing of a key, together with the tools that changed it.
pub fn finish(ed: &mut Editor, session: &mut Session) {
    if edited(session).is_none() {
        return;
    }
    // They can be open on a linked copy, which has the same key.
    let doc = session.doc();
    ed.mesh_edit.take_if(|edit| is_edited(doc, edit.id));
    ed.sculpt.take_if(|sculpt| is_edited(doc, sculpt.id));
    let begun = std::mem::take(&mut ed.morphing).begun;
    if begun == Some(session.revision()) {
        session.undo();
    } else {
        session.leave_morphs();
    }
}

impl Editor {
    /// Follows undo, and ends the editing of a key as soon as something else is done.
    pub(crate) fn sync_morph(&mut self, session: &mut Session) {
        let now = edited(session);
        match (self.morphing.object, now) {
            (None, None) => {}
            (Some(id), None) => {
                // Going on would change the object at rest.
                self.mesh_edit.take_if(|edit| edit.id == id);
                self.sculpt.take_if(|sculpt| sculpt.id == id);
                self.morphing = Morphing::default();
            }
            (None, Some(id)) => {
                // Undo brought it back, or else it could not be undone any further.
                self.enter(Workspace::Model);
                (self.placing, self.hole, self.scatter, self.along) = (None, None, None, None);
                session.selection = vec![id];
                self.morphing = Morphing { object: Some(id), begun: None };
            }
            (Some(begun), Some(id)) => {
                let is_busy = self.is_placing() || self.hole.is_some() || self.painting.is_some();
                let is_other = begun != id || session.selection != [id];
                if is_other || self.workspace != Workspace::Model || is_busy || self.draw2d.is_some() {
                    finish(self, session);
                }
            }
        }
    }
}
