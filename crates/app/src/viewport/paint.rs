//! Paint tool.

use super::View;
use super::selecting::hit;
use crate::editor::Editor;
use eframe::egui::Pos2;
use polyonga_core::geometry::{DIRECT_SWATCH, MeshOp, Shape};
use polyonga_core::{Instance, Session};

/// Colors the part of the shape under the pointer; `pick_color` reads the color instead.
pub(super) fn paint(view: &View, pos: Pos2, pick_color: bool, ed: &mut Editor, session: &mut Session) {
    let Some(hit) = hit(view, pos, ed, session) else { return };
    let Some(instance) = ed.instance(session, hit.id) else { return };
    if pick_color {
        ed.swatch = instance.mesh.swatches[hit.face];
        return;
    }
    let swatch = ed.active_swatch(session);
    let result = paint_face(&instance, hit.face, swatch, session);
    ed.report(result);
}

fn paint_face(instance: &Instance, face: usize, swatch: u16, session: &mut Session) -> Result<(), String> {
    let (id, slot) = (instance.id, instance.mesh.mesh.faces[face].slot);
    session.edit(|doc| {
        let object = doc.require(id)?;
        if matches!(object.shape, Some(Shape::Mesh(_))) && object.modifiers.is_empty() {
            return doc.edit_mesh(id, &MeshOp::PaintFaces { faces: vec![face], swatch }).map(|_| ());
        }
        if slot & DIRECT_SWATCH != 0 {
            return Err("this color comes from another shape or a painted face; change it there".into());
        }
        doc.get_mut(id)?.set_slot_color(slot as usize, swatch);
        Ok(())
    })
}
