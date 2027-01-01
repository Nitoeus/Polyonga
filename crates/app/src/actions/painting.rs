//! Commands for painting on objects.

use crate::editor::{Editor, Tool};
use crate::painting::Painting;
use crate::workspace::Workspace;
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::{Document, ObjectId, Session};

type Result = std::result::Result<(), String>;

pub(super) fn toggle(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.painting.take().is_some() {
        return Ok(());
    }
    if let Some(id) = canvas(session) {
        session.selection = vec![id];
        return start(ed, session);
    }
    if session.doc().is_empty() {
        return Err("select one shape first".into());
    }
    // The next click tells which object is meant.
    ed.enter(Workspace::Color);
    ed.open_uv(false);
    ed.tool = Tool::Canvas;
    (ed.mesh_edit, ed.sculpt, ed.placing) = (None, None, None);
    Ok(())
}

/// The selected shape, or the only one that there is.
fn canvas(session: &Session) -> Option<ObjectId> {
    let doc: &Document = session.doc();
    let is_shape = |id: &ObjectId| doc.get(*id).is_some_and(|o| !o.is_group());
    if let [id] = session.selection[..] {
        return Some(id).filter(is_shape);
    }
    if !session.selection.is_empty() {
        return None;
    }
    let operands = doc.operands();
    let is_free = |id: &ObjectId| !operands.contains_key(id) && doc.is_shown(*id) && !doc.is_locked(*id);
    let mut shapes = doc.objects().iter().map(|o| o.id).filter(|id| is_shape(id) && is_free(id));
    shapes.next().filter(|_| shapes.next().is_none())
}

/// Makes the brush larger or smaller.
pub(super) fn resize(ed: &mut Editor, factor: f32) {
    if let Some(painting) = &mut ed.painting {
        let sizes = painting.sizes();
        painting.radius = (painting.radius * factor).clamp(*sizes.start(), *sizes.end());
    }
}

fn start(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.painting.is_some() {
        return Ok(());
    }
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    if session.doc().is_locked(id) {
        return Err("the object is locked".into());
    }
    let color = session.doc().palette.get(ed.active_swatch(session)).color;
    let painting = Painting::start(session, id, ed.uv.plan, color, &mut ed.evaluator)?;
    ed.enter(Workspace::Color);
    ed.open_uv(false);
    ed.uv.is_split = false;
    ed.tool = Tool::Select;
    (ed.mesh_edit, ed.placing) = (None, None);
    ed.painting = Some(painting);
    Ok(())
}

pub(super) fn take_tool(ed: &mut Editor, session: &mut Session, tool: PaintTool) -> Result {
    start(ed, session)?;
    if let Some(painting) = &mut ed.painting {
        painting.tool = tool;
    }
    Ok(())
}
