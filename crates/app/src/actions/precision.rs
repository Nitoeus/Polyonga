//! Lining things up and working on both sides at once.

use super::objects::selected;
use crate::editor::Editor;
use glam::Vec3;
use polyonga_core::Session;
use polyonga_core::geometry::{Axis, MeshOp, Place};

type Result = std::result::Result<(), String>;

/// Aligns the selected objects or points, or spreads them evenly without a place.
pub(super) fn arrange(ed: &mut Editor, session: &mut Session, axis: Axis, place: Option<Place>) -> Result {
    if let Some(edit) = &mut ed.mesh_edit {
        let Some(mesh) = edit.mesh(session.doc()) else { return Ok(()) };
        let verts = edit.touched(mesh);
        // Points line up along the axis of the object that is closest to the wanted one.
        let local = edit.world(session.doc()).inverse().transform_vector3(axis.vec());
        let closest = local.abs().max_position();
        let axis = Axis::ALL[closest];
        let place = match place {
            Some(Place::Start) if local[closest] < 0.0 => Some(Place::End),
            Some(Place::End) if local[closest] < 0.0 => Some(Place::Start),
            other => other,
        };
        return edit.run(
            session,
            match place {
                Some(place) => MeshOp::AlignVerts { verts, axis, place },
                None => MeshOp::SpreadVerts { verts, axis },
            },
        );
    }
    let ids = selected(session)?;
    let boxes = ed.evaluator.boxes(session.doc(), &ids);
    session.edit(|doc| match place {
        Some(place) => doc.align(&boxes, axis, place),
        None => doc.distribute(&boxes, axis),
    })
}

pub(super) fn set_symmetry(ed: &mut Editor, session: &Session, axis: Option<Axis>) {
    if let Some(sculpt) = &mut ed.sculpt {
        sculpt.set_symmetry(axis);
        return;
    }
    if let Some(painting) = &mut ed.painting {
        painting.set_symmetry(axis);
        return;
    }
    if let Some(edit) = &mut ed.mesh_edit
        && let Some(mesh) = edit.mesh(session.doc())
    {
        edit.set_symmetry(axis, mesh);
    }
}

/// Repairs broken symmetry. The half with the selection stays, or the higher one without.
pub(super) fn mirror_half(ed: &mut Editor, session: &mut Session) -> Result {
    let Some(edit) = &mut ed.mesh_edit else { return Ok(()) };
    let Some(mesh) = edit.mesh(session.doc()) else { return Ok(()) };
    if edit.symmetry.is_none() {
        edit.set_symmetry(Some(Axis::X), mesh);
    }
    let Some(plane) = edit.symmetry else { return Ok(()) };
    let points = edit.touched(mesh).into_iter().map(|v| mesh.positions[v as usize]);
    let positive = points.map(|p: Vec3| plane.side(p)).sum::<f32>() >= 0.0;
    edit.run(session, MeshOp::MirrorHalf { axis: plane.axis, at: Some(plane.at), positive })
}
