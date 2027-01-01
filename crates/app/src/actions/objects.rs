//! Commands that change the selected objects.

use crate::editor::Editor;
use glam::{Mat4, Vec3};
use polyonga_core::geometry::{Axis, MeshOp};
use polyonga_core::{ObjectId, Session, project};

pub(crate) fn selected(session: &Session) -> Result<Vec<ObjectId>, String> {
    let ids = session.doc().top_level(&session.selection);
    if ids.is_empty() { Err("select something first".into()) } else { Ok(ids) }
}

/// Puts the selected objects on the clipboard as a small project.
pub(super) fn copy(ed: &mut Editor, session: &Session) -> Result<(), String> {
    let ids = selected(session)?;
    ed.copied = Some(project::to_json(&session.doc().extract(&ids)?)?);
    Ok(())
}

pub(super) fn nudge(ed: &mut Editor, session: &mut Session, direction: Vec3) -> Result<(), String> {
    // Arrows follow the axis that is closest to their direction on the screen.
    let quarter = std::f32::consts::FRAC_PI_2;
    let turn = Mat4::from_rotation_y((ed.camera.yaw / quarter).round() * quarter);
    let offset = (turn.transform_vector3(direction)).round() * ed.settings.grid;
    if let Some(edit) = &mut ed.mesh_edit {
        let Some(mesh) = edit.mesh(session.doc()) else { return Ok(()) };
        let verts = edit.touched(mesh);
        let (world, radius) = (session.doc().world_matrix(edit.id), edit.reach());
        let offset = world.inverse().transform_vector3(offset);
        return if verts.is_empty() { Ok(()) } else { edit.run(session, MeshOp::MoveVerts { verts, offset, radius }) };
    }
    let ids = selected(session)?;
    let step = Mat4::from_translation(offset);
    session.edit(|doc| ids.iter().try_for_each(|&id| doc.set_world_matrix(id, step * doc.world_matrix(id))))
}

pub(super) fn delete(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    let Some(edit) = &mut ed.mesh_edit else {
        let ids = selected(session)?;
        return session.edit(|doc| doc.delete(&ids));
    };
    if let Some(knife) = &mut edit.knife {
        knife.take_back();
        return Ok(());
    }
    if edit.is_cutting() {
        return Ok(());
    }
    let Some(mesh) = edit.mesh(session.doc()) else { return Ok(()) };
    // Without its corners a face cannot exist, so deleting points deletes their faces.
    let verts = &edit.verts;
    let touches = |f: &usize| {
        let face = &mesh.faces[*f];
        edit.faces.contains(f)
            || face.verts.iter().any(|v| verts.contains(v))
            || face.edges().any(|(a, b)| edit.edges.contains(&(a.min(b), a.max(b))))
    };
    let faces: Vec<usize> = (0..mesh.faces.len()).filter(touches).collect();
    if faces.is_empty() {
        return Err("select something first".into());
    }
    if faces.len() == mesh.faces.len() {
        return Err("the last face cannot be deleted; delete the object instead".into());
    }
    edit.run(session, MeshOp::DeleteFaces { faces })
}

/// Selected objects that have a shape of their own.
pub fn shapes(session: &Session) -> Result<Vec<ObjectId>, String> {
    let is_shape = |id: &ObjectId| session.doc().get(*id).is_some_and(|o| !o.is_group());
    let ids: Vec<_> = session.selection.iter().copied().filter(is_shape).collect();
    if ids.is_empty() { Err("select one shape first".into()) } else { Ok(ids) }
}

pub(super) fn set_smooth(session: &mut Session, angle: f32) -> Result<(), String> {
    let ids = shapes(session)?;
    session.edit(|doc| ids.iter().try_for_each(|&id| doc.get_mut(id).map(|o| o.smooth = angle)))
}

pub(super) fn group(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    let ids = selected(session)?;
    let bounds = ed.selection_bounds(session);
    let origin = if bounds.is_empty() { Vec3::ZERO } else { bounds.center().with_y(bounds.min.y) };
    let name = ed.i18n().t("object.group");
    session.selection = vec![session.edit(|doc| doc.group(&ids, name, origin))?];
    Ok(())
}

pub(super) fn ungroup(session: &mut Session) -> Result<(), String> {
    let ids = selected(session)?;
    session.selection = session.edit(|doc| {
        let mut out = Vec::new();
        for id in ids {
            if doc.require(id)?.is_group() {
                out.extend(doc.ungroup(id)?);
            } else {
                out.push(id);
            }
        }
        Ok(out)
    })?;
    Ok(())
}

pub(super) fn drop_to_ground(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    let ids = selected(session)?;
    let moves = ids.into_iter().map(|id| (id, ed.evaluator.bounds(session.doc(), &[id])));
    let moves: Vec<_> = moves.filter(|(_, b)| !b.is_empty()).collect();
    session.edit(|doc| doc.drop_to_ground(&moves))
}

pub(super) fn flip(ed: &mut Editor, session: &mut Session, axis: Axis) -> Result<(), String> {
    let ids = selected(session)?;
    let center = ed.selection_bounds(session).center();
    session.edit(|doc| doc.flip(&ids, center, axis))
}
