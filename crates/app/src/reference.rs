//! Pictures to model after, seen from the front, the side and the top.

use crate::editor::{Editor, Tool};
use crate::workspace::Workspace;
use polyonga_core::image::Image;
use polyonga_core::{Document, Reference, Session, Side};
use polyonga_render::{Camera, Projection, Sheet};

/// Name of the settings, which are on the page for an empty selection.
pub const CARD: &str = "reference.title";

/// How exactly the camera has to look at a picture to see it.
const FACING: f32 = 0.75;

/// Opens the settings.
pub fn show_page(ed: &mut Editor, session: &mut Session) {
    ed.enter(Workspace::Model);
    (ed.mesh_edit, ed.sculpt, ed.painting, ed.placing, ed.hole) = (None, None, None, None, None);
    session.selection.clear();
    ed.settings.inspector = true;
    ed.settings.opened.insert(CARD.into());
}

/// Whether a camera sees the pictures of a side, from the front or through the model.
pub fn is_facing(camera: &Camera, side: Side) -> bool {
    camera.backward().dot(side.normal()).abs() > FACING
}

/// Side that the camera looks at.
pub fn seen_side(camera: &Camera) -> Option<Side> {
    Side::ALL.into_iter().find(|&side| is_facing(camera, side))
}

/// Pictures that the camera sees right now.
pub fn sheets(ed: &Editor, doc: &Document) -> Vec<Sheet> {
    let is_seen = |r: &&Reference| is_facing(&ed.camera, r.side) && r.opacity > 0.0;
    let sheet = |r: &Reference| {
        let ([right, up], half) = (r.side.axes(), doc.reference_size(r) * 0.5);
        Some(Sheet {
            picture: doc.image(r.picture)?.clone(),
            center: r.middle(),
            right: right * half.x,
            up: up * half.y,
            opacity: r.opacity,
            in_front: r.in_front,
        })
    };
    doc.references().iter().filter(is_seen).filter_map(sheet).collect()
}

/// The picture that can be dragged: only while its settings are open, so that it stays in place
/// during all other work.
pub fn movable<'a>(ed: &Editor, session: &'a Session) -> Option<&'a Reference> {
    let is_open = ed.settings.inspector && ed.settings.opened.contains(CARD);
    let is_busy = ed.mesh_edit.is_some() || ed.sculpt.is_some() || ed.painting.is_some() || ed.is_placing();
    let is_free = session.selection.is_empty() && matches!(ed.tool, Tool::Select | Tool::Move);
    if ed.workspace != Workspace::Model || !is_open || !is_free || is_busy {
        return None;
    }
    session.doc().references().iter().find(|r| !r.locked && is_facing(&ed.camera, r.side))
}

/// Looks straight at a picture.
pub fn look_at(ed: &mut Editor, doc: &Document, side: Side) {
    let (yaw, pitch) = match side {
        Side::Front => (0.0, 0.0),
        Side::Side => (90f32, 0.0),
        Side::Top => (0.0, 1.55),
    };
    (ed.camera.yaw, ed.camera.pitch) = (yaw.to_radians(), pitch);
    ed.camera.projection = Projection::Orthographic;
    if let Some(reference) = doc.reference(side) {
        let ([right, up], half) = (side.axes(), doc.reference_size(reference) * 0.5);
        let corner = right * half.x + up * half.y;
        let mirrored = right * half.x - up * half.y;
        let middle = reference.middle();
        ed.camera.fit([corner, -corner, mirrored, -mirrored].map(|c| middle + c * 1.15), ed.aspect);
    }
}

pub fn put(ed: &mut Editor, session: &mut Session, side: Side, name: &str, image: Image) -> Result<(), String> {
    session.set_gesture(false);
    session.edit(|doc| doc.add_reference(side, name, image))?;
    show_page(ed, session);
    ed.reference = side;
    look_at(ed, session.doc(), side);
    Ok(())
}
