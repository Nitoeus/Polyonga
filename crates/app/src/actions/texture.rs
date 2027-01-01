//! Commands for laying objects flat and for pictures on them.

use super::objects::shapes;
use crate::editor::Editor;
use crate::workspace::Workspace;
use polyonga_core::image::Image;
use polyonga_core::{Document, ObjectId, Pattern, Session, Texture, Unwrap};

type Result = std::result::Result<(), String>;

/// Opens the settings for pictures on surfaces.
pub(super) fn show_page(ed: &mut Editor) {
    ed.enter(Workspace::Color);
    ed.open_uv(true);
}

/// Lays every selected shape flat that is not flat already.
pub(super) fn unwrap(ed: &mut Editor, session: &mut Session) -> Result {
    let (ids, plan) = (shapes(session)?, ed.uv.plan);
    session.edit(|doc| ids.iter().try_for_each(|&id| flatten(doc, id, plan)))?;
    show_page(ed);
    ed.uv.is_split = true;
    Ok(())
}

fn flatten(doc: &mut Document, id: ObjectId, plan: Unwrap) -> Result {
    if doc.require(id)?.unwrap.is_some() { Ok(()) } else { doc.unwrap_object(id, plan) }
}

/// Opens the settings for baking, or closes them and stops the work.
pub(super) fn toggle_baking(ed: &mut Editor, session: &Session) -> Result {
    if ed.baking.take().is_some() {
        return Ok(());
    }
    super::objects::selected(session)?;
    show_page(ed);
    (ed.mesh_edit, ed.sculpt, ed.painting, ed.placing) = (None, None, None, None);
    ed.baking = Some(Default::default());
    Ok(())
}

pub(super) fn remove(session: &mut Session) -> Result {
    let ids = shapes(session)?;
    session.edit(|doc| ids.iter().try_for_each(|&id| doc.remove_unwrap(id)))
}

/// Shows the flat surface next to the model, or only the model.
pub(super) fn toggle_view(ed: &mut Editor) {
    let was_shown = ed.shows_uv();
    if ed.painting.is_none() {
        show_page(ed);
    }
    ed.uv.is_split = !was_shown;
}

pub(super) fn set(ed: &Editor, session: &mut Session, pattern: Option<Pattern>) -> Result {
    let (ids, plan) = (shapes(session)?, ed.uv.plan);
    session.edit(|doc| ids.iter().try_for_each(|&id| put(doc, id, pattern, plan)))
}

fn put(doc: &mut Document, id: ObjectId, pattern: Option<Pattern>, plan: Unwrap) -> Result {
    let Some(pattern) = pattern else { return doc.set_texture(id, None) };
    flatten(doc, id, plan)?;
    let old = doc.require(id)?.texture;
    doc.set_texture(id, Some(old.map_or(Texture::new(pattern), |t| Texture { pattern, ..t })))
}

/// Puts a picture from a file on the selected shapes.
pub fn put_picture(ed: &Editor, session: &mut Session, name: &str, image: Image) -> Result {
    let (ids, plan) = (shapes(session)?, ed.uv.plan);
    session.set_gesture(false);
    session.edit(|doc| {
        let pattern = Pattern::Image(doc.add_image(name, image));
        ids.iter().try_for_each(|&id| put(doc, id, Some(pattern), plan))
    })
}
