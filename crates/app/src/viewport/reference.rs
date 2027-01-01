//! Dragging a picture that the model is made after.

use super::View;
use crate::editor::Editor;
use crate::reference::movable;
use eframe::egui::Pos2;
use glam::Vec3;
use polyonga_core::{Reference, Session};

/// The picture before it was moved.
pub struct Grabbed {
    before: Reference,
    from: Vec3,
}

fn point(view: &View, pos: Pos2, reference: &Reference) -> Option<Vec3> {
    view.ray(pos).hit_plane(reference.middle(), reference.side.normal())
}

/// Takes the picture below the pointer when it can be moved.
pub fn grab(view: &View, pos: Pos2, ed: &Editor, session: &Session) -> Option<Grabbed> {
    let before = *movable(ed, session)?;
    let from = point(view, pos, &before)?;
    let (offset, half) = (from - before.middle(), session.doc().reference_size(&before) * 0.5);
    let [right, up] = before.side.axes();
    let is_on = offset.dot(right).abs() <= half.x && offset.dot(up).abs() <= half.y;
    is_on.then_some(Grabbed { before, from })
}

pub fn drag(grabbed: &Grabbed, view: &View, pos: Pos2, ed: &mut Editor, session: &mut Session) {
    let Some(to) = point(view, pos, &grabbed.before) else { return };
    let (way, [right, up]) = (to - grabbed.from, grabbed.before.side.axes());
    let mut moved = grabbed.before;
    moved.center += glam::Vec2::new(way.dot(right), way.dot(up));
    session.set_gesture(true);
    let result = session.edit(|doc| doc.set_reference(moved));
    ed.report(result);
}
