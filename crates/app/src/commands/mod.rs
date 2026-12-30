//! Every command in one place. Menus, shortcuts, tool buttons and the search read this list.

mod make;
pub mod search;
mod table;

pub use make::SEARCH;
pub use table::COMMANDS;

use crate::actions::Action;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use eframe::egui::KeyboardShortcut;
use polyonga_core::{Object, Session};

#[derive(Clone, Copy)]
pub struct Command {
    /// Key of the name, which also identifies the command.
    pub id: &'static str,
    /// Key of the menu or panel it belongs to.
    pub group: &'static str,
    pub icon: Icon,
    pub shortcut: Option<KeyboardShortcut>,
    pub needs: Needs,
    pub mcp: Mcp,
    pub action: fn(&Editor, &Session) -> Action,
}

impl Command {
    /// Panics for unknown names, which the tests would find.
    pub fn get(id: &str) -> &'static Self {
        COMMANDS.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("unknown command {id}"))
    }

    /// Name without the key that some tooltips add in brackets.
    pub fn name(&self, i18n: I18n) -> &'static str {
        let name = i18n.t(self.id);
        name.split_once(" (").map_or(name, |(name, _)| name)
    }
}

/// How an AI program does the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mcp {
    Tool(&'static str),
    /// Only makes sense for the person in front of the window, for this reason.
    Person(&'static str),
}

/// What a command works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    Model,
    Selection,
    Shape,
    OneShape,
    SeveralShapes,
    Undo,
    Redo,
    Clipboard,
    MeshEdit,
    /// Editing points, shaping with brushes or painting.
    Symmetric,
    Elements,
    Points,
    OneEdge,
    Edges,
    Faces,
    EdgesOrFaces,
    /// Two or more objects, or points of the edited mesh.
    Several,
    Three,
    /// Two edges or two faces to connect.
    Pair,
    /// A cut that has begun.
    Cut,
    /// An edited mesh that remembers its shape.
    Edited,
    Modifiers,
    /// Something that can get a skeleton.
    Riggable,
    /// A model with a skeleton.
    Rig,
    Bone,
    /// A skeleton that ready movements fit to.
    Person,
    /// A model with painted weights.
    Painted,
    Clip,
    /// Selected keys of a clip.
    Keys,
}

impl Needs {
    /// Key of the text that tells what to do first; `None` when nothing is missing.
    pub fn missing(self, ed: &Editor, session: &Session) -> Option<&'static str> {
        let doc = session.doc();
        let is_shape = |id| doc.get(id).is_some_and(|o| !o.is_group());
        let selection = &session.selection;
        let one = |is: fn(&Object) -> bool| selection.len() == 1 && doc.get(selection[0]).is_some_and(|o| is(o));
        let edit = ed.mesh_edit.as_ref();
        let count = || match edit {
            Some(edit) => edit.mesh(doc).map_or(0, |mesh| edit.touched(mesh).len()),
            None => doc.top_level(selection).len(),
        };
        let (is_met, text) = match self {
            Self::Nothing => (true, ""),
            Self::Model => (!doc.is_empty(), "need.model"),
            Self::Selection => (!selection.is_empty(), "need.selection"),
            Self::Shape => (selection.iter().any(|&id| is_shape(id)), "need.shape"),
            Self::OneShape => (selection.len() == 1 && is_shape(selection[0]), "need.shape"),
            Self::SeveralShapes => (selection.len() > 1 && selection.iter().all(|&id| is_shape(id)), "need.shapes"),
            Self::Several => (count() > 1, "need.several"),
            Self::Three => (count() > 2, "need.three"),
            Self::Undo => (session.can_undo(), "need.change"),
            Self::Redo => (session.can_redo(), "need.undo"),
            Self::Clipboard => (!ed.clipboard.is_empty(), "need.clipboard"),
            Self::MeshEdit => (edit.is_some(), "need.mesh"),
            Self::Symmetric => (edit.is_some() || ed.sculpt.is_some() || ed.painting.is_some(), "need.mesh"),
            Self::Points => (edit.is_some_and(|e| e.verts.len() > 1 || !e.edges.is_empty()), "need.points"),
            Self::OneEdge => (edit.is_some_and(|e| e.edges.len() == 1), "need.edge"),
            Self::Faces => (edit.is_some_and(|e| !e.faces.is_empty()), "need.faces"),
            Self::Elements => (edit.is_some_and(|e| !e.is_empty()), "need.elements"),
            Self::Edges => (edit.is_some_and(|e| !e.edges.is_empty()), "need.edges"),
            Self::EdgesOrFaces => (edit.is_some_and(|e| !e.edges.is_empty() || !e.faces.is_empty()), "need.sides"),
            Self::Pair => (edit.is_some_and(|e| e.edges.len() > 1 || e.faces.len() > 1), "need.pair"),
            Self::Cut => (edit.and_then(|e| e.knife.as_ref()).is_some_and(|k| k.is_ready()), "need.cut"),
            Self::Edited => (one(|o| o.source.is_some()), "need.edited"),
            Self::Riggable => (!ed.riggable(session).is_empty(), "need.selection"),
            Self::Rig => (ed.rig_target(session).is_some(), "need.rig"),
            Self::Bone => (ed.target_bone(session).is_some(), "need.bone"),
            Self::Person => (ed.rig_target(session).is_some_and(|(_, rig)| rig.is_person()), "need.person"),
            Self::Clip => (ed.chosen_clip(session).is_some(), "need.clip"),
            Self::Keys => (!ed.animating.keys.is_empty(), "need.keys"),
            Self::Painted => {
                let is_painted = |id| doc.get(id).is_some_and(|o| o.weights.is_some());
                let target = ed.rig_target(session);
                (target.is_some_and(|(root, _)| doc.subtree(root).into_iter().any(is_painted)), "need.weights")
            }
            Self::Modifiers => (one(|o| !o.is_group() && !o.modifiers.is_empty()), "need.modifiers"),
        };
        (!is_met).then_some(text)
    }
}
