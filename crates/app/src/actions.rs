//! Commands of menus, buttons and shortcuts.

use crate::dialogs::{Dialog, Next};
use crate::draw2d::Draw2d;
use crate::editor::{Editor, Tool};
use crate::files::FileTask;
use crate::mesh_edit::{Element, MeshEdit};
use crate::picture::PictureDialog;
use crate::placing::Placing;
use glam::{Mat4, Vec3};
use polyonga_core::geometry::{Axis, BooleanOp, MeshOp, Shape};
use polyonga_core::library::Part;
use polyonga_core::{ObjectId, Session, project};
use polyonga_export::Format;
use polyonga_render::Projection;
use std::path::PathBuf;

pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Export(Format, bool),
    Picture,
    OpenPath(PathBuf),
    ImportKit,
    ImportModel,
    SavePart,
    Settings,
    Help,
    Quit,
    Undo,
    Redo,
    Delete,
    Duplicate,
    Copy,
    Cut,
    /// Text of the clipboard.
    Paste(String),
    /// Moves the selection by grid steps to the right, up and to the back, as seen on the
    /// screen.
    Nudge(Vec3),
    Group,
    Ungroup,
    Boolean(BooleanOp),
    DropToGround,
    Flip(Axis),
    SelectAll,
    Deselect,
    SetTool(Tool),
    Frame,
    /// Yaw and pitch in degrees.
    Look(f32, f32),
    ToggleProjection,
    ToggleMeshEdit,
    SetElement(Element),
    Mesh(MeshOp),
    Place(Part),
    Draw(Box<Draw2d>),
}

pub fn run(ed: &mut Editor, session: &mut Session, action: Action) {
    session.set_gesture(false);
    let result = perform(ed, session, action);
    ed.report(result);
}

fn perform(ed: &mut Editor, session: &mut Session, action: Action) -> Result<(), String> {
    match action {
        Action::New => ed.leave(session, Next::New),
        Action::Open => ed.leave(session, Next::Open(None)),
        Action::Quit => ed.leave(session, Next::Quit),
        Action::Save => ed.files.push(FileTask::Save(None)),
        Action::SaveAs => ed.files.push(FileTask::SaveAs(None)),
        Action::Export(format, selected) => {
            let ids = selected.then(|| session.selection.clone());
            ed.files.push(FileTask::Export(format, ids));
        }
        Action::OpenPath(path) => ed.leave(session, Next::Open(Some(path))),
        Action::ImportKit => ed.files.push(FileTask::ImportKit(None)),
        Action::ImportModel => ed.files.push(FileTask::ImportModel(None)),
        Action::Picture => ed.dialog = Some(Dialog::Picture(Box::new(PictureDialog::new(ed.camera)))),
        Action::SavePart => {
            let first = *session.selection.first().ok_or("select something first")?;
            let name = session.doc().require(first)?.name.clone();
            ed.dialog = Some(Dialog::SavePart { kit: String::new(), name });
        }
        Action::Settings => ed.dialog = Some(Dialog::Settings),
        Action::Help => ed.dialog = Some(Dialog::Help),
        Action::Undo => {
            session.undo();
        }
        Action::Redo => {
            session.redo();
        }
        Action::Delete => delete(ed, session)?,
        Action::Duplicate => {
            let ids = selected(session)?;
            session.selection = session.edit(|doc| doc.duplicate(&ids))?;
            // The copy sits exactly on the original, so moving is the next step.
            ed.tool = if ed.tool == Tool::Select { Tool::Move } else { ed.tool };
        }
        Action::Copy => copy(ed, session)?,
        Action::Cut => {
            let ids = selected(session)?;
            copy(ed, session)?;
            session.edit(|doc| doc.delete(&ids))?;
        }
        Action::Paste(text) => {
            let copied = project::from_json(&text).map_err(|_| "the clipboard holds no Polyonga objects")?;
            ed.reset_modes();
            session.selection = session.edit(|doc| doc.merge(&copied))?;
            ed.tool = if ed.tool == Tool::Select { Tool::Move } else { ed.tool };
        }
        Action::Nudge(direction) => nudge(ed, session, direction)?,
        Action::Group => {
            let ids = selected(session)?;
            let bounds = ed.selection_bounds(session);
            let origin = if bounds.is_empty() { Vec3::ZERO } else { bounds.center().with_y(bounds.min.y) };
            let name = ed.i18n().t("object.group");
            session.selection = vec![session.edit(|doc| doc.group(&ids, name, origin))?];
        }
        Action::Ungroup => {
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
        }
        Action::Boolean(op) => {
            let [target, operands @ ..] = &session.selection[..] else { return Ok(()) };
            let (target, operands) = (*target, operands.to_vec());
            session.edit(|doc| operands.iter().try_for_each(|&o| doc.boolean(target, o, op)))?;
            session.selection = vec![target];
        }
        Action::DropToGround => {
            let ids = selected(session)?;
            let moves = ids.into_iter().map(|id| (id, ed.evaluator.bounds(session.doc(), &[id])));
            let moves: Vec<_> = moves.filter(|(_, b)| !b.is_empty()).collect();
            session.edit(|doc| {
                moves.iter().try_for_each(|&(id, bounds)| {
                    let down = Mat4::from_translation(Vec3::NEG_Y * bounds.min.y);
                    doc.set_world_matrix(id, down * doc.world_matrix(id))
                })
            })?;
        }
        Action::Flip(axis) => {
            let ids = selected(session)?;
            let center = ed.selection_bounds(session).center();
            let mirror = Mat4::from_translation(center)
                * Mat4::from_scale(Vec3::ONE - axis.vec() * 2.0)
                * Mat4::from_translation(-center);
            session
                .edit(|doc| ids.iter().try_for_each(|&id| doc.set_world_matrix(id, mirror * doc.world_matrix(id))))?;
        }
        Action::SelectAll => match &mut ed.mesh_edit {
            Some(edit) => {
                if let Some(mesh) = edit.mesh(session.doc()) {
                    edit.select_all(mesh);
                }
            }
            None => session.selection = session.doc().children(None).filter(|o| !o.locked).map(|o| o.id).collect(),
        },
        Action::Deselect => deselect(ed, session),
        Action::SetTool(tool) => ed.tool = tool,
        Action::Frame => ed.frame(session),
        Action::Look(yaw, pitch) => {
            ed.camera.yaw = yaw.to_radians();
            ed.camera.pitch = pitch.to_radians().clamp(-1.55, 1.55);
        }
        Action::ToggleProjection => {
            ed.camera.projection = match ed.camera.projection {
                Projection::Perspective => Projection::Orthographic,
                Projection::Orthographic => Projection::Perspective,
            };
        }
        Action::ToggleMeshEdit => toggle_mesh_edit(ed, session)?,
        Action::SetElement(element) => {
            if let Some(edit) = &mut ed.mesh_edit
                && let Some(mesh) = edit.mesh(session.doc())
            {
                edit.set_element(element, mesh);
            }
        }
        Action::Mesh(op) => {
            if let Some(edit) = &mut ed.mesh_edit {
                edit.run(session, op)?;
            }
        }
        Action::Place(part) => {
            ed.mesh_edit = None;
            ed.placing = Some(Placing::new(part, &session.doc().palette)?);
        }
        Action::Draw(draw) => {
            ed.placing = None;
            ed.draw2d = Some(*draw);
        }
    }
    Ok(())
}

fn selected(session: &Session) -> Result<Vec<ObjectId>, String> {
    let ids = session.doc().top_level(&session.selection);
    if ids.is_empty() { Err("select something first".into()) } else { Ok(ids) }
}

/// Puts the selected objects on the clipboard as a small project.
fn copy(ed: &mut Editor, session: &Session) -> Result<(), String> {
    let ids = selected(session)?;
    ed.copied = Some(project::to_json(&session.doc().extract(&ids)?)?);
    Ok(())
}

fn nudge(ed: &mut Editor, session: &mut Session, direction: Vec3) -> Result<(), String> {
    // Arrows follow the axis that is closest to their direction on the screen.
    let quarter = std::f32::consts::FRAC_PI_2;
    let turn = Mat4::from_rotation_y((ed.camera.yaw / quarter).round() * quarter);
    let offset = (turn.transform_vector3(direction)).round() * ed.settings.grid;
    if let Some(edit) = &mut ed.mesh_edit {
        let Some(mesh) = edit.mesh(session.doc()) else { return Ok(()) };
        let verts = edit.touched(mesh);
        let world = session.doc().world_matrix(edit.id);
        let offset = world.inverse().transform_vector3(offset);
        return if verts.is_empty() { Ok(()) } else { edit.run(session, MeshOp::MoveVerts { verts, offset }) };
    }
    let ids = selected(session)?;
    let step = Mat4::from_translation(offset);
    session.edit(|doc| ids.iter().try_for_each(|&id| doc.set_world_matrix(id, step * doc.world_matrix(id))))
}

fn delete(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    let Some(edit) = &mut ed.mesh_edit else {
        let ids = selected(session)?;
        return session.edit(|doc| doc.delete(&ids));
    };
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

/// Escape leaves the innermost mode first.
fn deselect(ed: &mut Editor, session: &mut Session) {
    if ed.placing.take().is_some() {
        return;
    }
    match &mut ed.mesh_edit {
        Some(edit) if !edit.is_empty() => edit.clear(),
        Some(_) => ed.mesh_edit = None,
        None => session.selection.clear(),
    }
}

fn toggle_mesh_edit(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    if ed.mesh_edit.take().is_some() {
        return Ok(());
    }
    let [id] = session.selection[..] else { return Err("select one shape first".into()) };
    let was_mesh = matches!(session.doc().require(id)?.shape, Some(Shape::Mesh(_)));
    let evaluated = ed.evaluator.object(session.doc(), id);
    ed.mesh_edit = Some(MeshEdit::start(session, id, &evaluated)?);
    if !was_mesh {
        let text = ed.i18n().t("mesh.converted");
        ed.toasts.info(text);
    }
    if matches!(ed.tool, Tool::Select | Tool::Paint) {
        ed.tool = Tool::Move;
    }
    Ok(())
}
