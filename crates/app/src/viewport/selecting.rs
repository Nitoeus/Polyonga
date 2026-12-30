//! What a click or a box in the 3D view selects.

use super::paint::paint;
use super::{View, mesh_input};
use crate::editor::{Editor, Tool};
use eframe::egui::{Modifiers, Pos2, Rect};
use polyonga_core::{Instance, ObjectId, Session};
use polyonga_render::pick::{Hit, pick};

/// Surface under the pointer, ignoring locked objects.
pub fn hit(view: &View, pos: Pos2, ed: &mut Editor, session: &Session) -> Option<Hit> {
    let doc = session.doc();
    pick(&view.ray(pos), ed.scene(session).iter().filter(|i| !i.is_operand && !doc.is_locked(i.id)))
}

/// A click selects the whole group, unless the user already works inside of it.
pub fn click_target(id: ObjectId, session: &Session) -> ObjectId {
    let doc = session.doc();
    let root = doc.root_of(id);
    let inside = session.selection.iter().any(|&s| s != root && doc.root_of(s) == root);
    if inside { id } else { root }
}

pub fn click(view: &View, pos: Pos2, keys: Modifiers, ed: &mut Editor, session: &mut Session) {
    if matches!(ed.tool, Tool::Paint | Tool::Pick) {
        paint(view, pos, keys.alt || ed.tool == Tool::Pick, ed, session);
    } else if ed.mesh_edit.as_ref().is_some_and(|e| e.knife.is_some()) {
        super::knife::click(view, pos, ed, session);
    } else if ed.mesh_edit.is_some() {
        mesh_input::click(view, pos, keys.shift || keys.command, ed, session);
    } else {
        match hit(view, pos, ed, session) {
            Some(hit) => {
                let target = click_target(hit.id, session);
                session.select(target, keys.shift || keys.command);
            }
            None if !keys.shift => session.selection.clear(),
            None => {}
        }
    }
}

pub fn select_box(view: &View, area: Rect, extend: bool, ed: &mut Editor, session: &mut Session) {
    if area.size().min_elem() < 3.0 && area.size().max_elem() < 6.0 {
        return;
    }
    if ed.mesh_edit.is_some() {
        mesh_input::select_box(view, area, extend, ed, session);
        return;
    }
    if !extend {
        session.selection.clear();
    }
    let found: Vec<ObjectId> = {
        let doc = session.doc();
        let inside = |i: &&Instance| {
            let center = view.project(i.bounds().center());
            !i.is_operand && !doc.is_locked(i.id) && center.is_some_and(|c| area.contains(c))
        };
        ed.scene(session).iter().filter(inside).map(|i| doc.root_of(i.id)).collect()
    };
    for id in found {
        if !session.selection.contains(&id) {
            session.selection.push(id);
        }
    }
}
