//! The tool that puts linked copies along a line, and changes such rows later.

mod line;

pub use line::{AlongTool, Spot};

use crate::actions::selected;
use crate::editor::{Editor, Tool};
use crate::workspace::Workspace;
use polyonga_core::{Along, ObjectId, Session};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlongAction {
    /// Takes the tool, or puts it away and keeps the copies.
    Toggle,
    /// Changes the line of the selected copies.
    Edit,
    /// Turns every copy by a quarter.
    Turn,
    /// Removes the place under the pointer, or else the last one.
    Remove,
    /// Takes the last change of the line back.
    Undo,
    /// Brings it back again.
    Redo,
}

/// The row that the selection belongs to.
pub fn selected_row(session: &Session) -> Option<ObjectId> {
    let &[id] = &session.selection[..] else { return None };
    session.doc().row_of(id).map(|(group, _)| group)
}

pub fn run(ed: &mut Editor, session: &mut Session, action: AlongAction) -> Result<(), String> {
    let i18n = ed.i18n();
    match (action, &mut ed.along) {
        // The line of a row itself can be changed; its copies can also get a new one.
        (AlongAction::Toggle, None) if selected_row(session).is_some_and(|row| session.selection == [row]) => {
            edit(ed, session)
        }
        (AlongAction::Toggle, None) => start(ed, session),
        (AlongAction::Edit, _) => edit(ed, session),
        (AlongAction::Toggle, Some(_)) => {
            finish(ed, session);
            Ok(())
        }
        (AlongAction::Turn, Some(tool)) => {
            let how = Along { quarters: (tool.how.quarters + 1) % 4, ..tool.how };
            tool.change(how, session, i18n)
        }
        (AlongAction::Remove, Some(tool)) => tool.remove(session, i18n),
        (AlongAction::Undo, Some(tool)) => tool.undo(session, i18n),
        (AlongAction::Redo, Some(tool)) => tool.redo(session, i18n),
        (_, None) => Ok(()),
    }
}

fn start(ed: &mut Editor, session: &Session) -> Result<(), String> {
    let sources = selected(session)?;
    let unit = ed.evaluator.unit(session.doc(), &sources).ok_or("select something first")?;
    begin(ed, AlongTool::new(sources, unit, session));
    Ok(())
}

fn edit(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    finish(ed, session);
    let group = selected_row(session).ok_or("this is no row along a line")?;
    if session.doc().is_locked(group) {
        return Err("the object is locked".into());
    }
    session.selection = vec![group];
    begin(ed, AlongTool::of_row(group, session).ok_or("this is no row along a line")?);
    Ok(())
}

fn begin(ed: &mut Editor, tool: AlongTool) {
    ed.enter(Workspace::Model);
    if !matches!(ed.tool, Tool::Select | Tool::Move | Tool::Rotate | Tool::Scale) {
        ed.set_tool(Tool::Move);
    }
    (ed.mesh_edit, ed.sculpt, ed.painting, ed.placing) = (None, None, None, None);
    (ed.hole, ed.scatter) = (None, None);
    ed.measured.clear();
    ed.along = Some(tool);
}

/// Ends the tool and keeps the copies, which are selected then.
pub fn finish(ed: &mut Editor, session: &mut Session) {
    if let Some(made) = ed.along.take().and_then(|tool| tool.made) {
        session.selection = vec![made.group];
    }
}

/// Ends the tool and takes the copies back.
pub fn cancel(ed: &mut Editor, session: &mut Session) {
    if let Some(made) = ed.along.take().and_then(|tool| tool.made) {
        made.take_back(session);
    }
}

impl Editor {
    /// Anything else that begins puts the tool away.
    pub(crate) fn sync_along(&mut self, session: &Session) {
        let is_editing = self.mesh_edit.is_some() || self.sculpt.is_some() || self.painting.is_some();
        let is_other = self.placing.is_some() || self.hole.is_some() || self.scatter.is_some();
        let evaluator = &mut self.evaluator;
        let is_gone = self.along.as_mut().is_some_and(|tool| !tool.follow(session, evaluator));
        if is_editing || is_other || self.draw2d.is_some() || is_gone || self.workspace != Workspace::Model {
            self.along = None;
        }
    }
}
