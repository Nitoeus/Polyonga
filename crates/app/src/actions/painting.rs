//! Commands for painting on objects.

use crate::editor::{Editor, Tool};
use crate::painting::Painting;
use crate::workspace::Workspace;
use polyonga_core::Session;
use polyonga_core::geometry::paint::PaintTool;

type Result = std::result::Result<(), String>;

pub(super) fn toggle(ed: &mut Editor, session: &mut Session) -> Result {
    if ed.painting.take().is_some() { Ok(()) } else { start(ed, session) }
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
    ed.open_uv(true);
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
