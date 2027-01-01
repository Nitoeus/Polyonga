//! Commands of menus, buttons and shortcuts.

mod animation;
mod deselect;
mod links;
mod look;
mod mesh;
mod objects;
mod painting;
mod precision;
mod rig;
mod sculpt;
mod texture;

use crate::along::AlongAction;
use crate::dialogs::search::Search;
use crate::dialogs::{Dialog, Next};
use crate::draw2d::Draw2d;
use crate::editor::{Editor, Tool};
use crate::files::FileTask;
use crate::mesh_edit::{Choice, Element};
use crate::model_export::ModelDialog;
use crate::morphing::MorphAction;
use crate::picture::PictureDialog;
use crate::placing::Placing;
use crate::workspace::Workspace;
pub use animation::AnimAction;
use glam::Vec3;
pub use links::{LinkAction, linked};
pub use look::LookAction;
pub(crate) use objects::selected;
pub use objects::shapes;
use objects::{copy, delete, drop_to_ground, flip, group, nudge, set_smooth, ungroup};
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::geometry::{Axis, BooleanOp, Brush, MeshOp, Modifier, Place};
use polyonga_core::library::Part;
use polyonga_core::{Finish, Object, ObjectId, ObjectModifier, Pattern, Session, Side, project};
use polyonga_export::Format;
use polyonga_render::{Light, Projection};
pub use rig::{RigAction, free_name};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
pub use texture::put_picture;

pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Export(Format, bool),
    Picture,
    /// Animation of the turning model.
    Turntable,
    OpenPath(PathBuf),
    /// Name of an example project.
    Example(&'static str),
    Tour,
    ImportKit,
    ImportModel,
    SavePart,
    Settings,
    Help,
    Search,
    Quit,
    Undo,
    Redo,
    Delete,
    Duplicate,
    /// Copies the last copy once more, moved by the same amount.
    Repeat,
    /// Copies colors and edges from one shape to others.
    CopyLook(LookAction),
    /// Copies that change together.
    Link(LinkAction),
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
    /// Lines the selection up, or spreads it evenly without a place.
    Arrange(Axis, Option<Place>),
    /// Repeats changes to points on the other side.
    Symmetry(Option<Axis>),
    MirrorHalf,
    SelectAll,
    /// Selects more, less or similar parts of the edited mesh.
    Choose(Choice),
    /// Hides everything except the selection, or shows everything again.
    ToggleAlone,
    Deselect,
    SetTool(Tool),
    Frame,
    /// Yaw and pitch in degrees.
    Look(f32, f32),
    ToggleProjection,
    /// Lighting of the 3D view.
    Light(Light),
    ToggleMeshEdit,
    /// Starts shaping with brushes, or ends it.
    ToggleSculpt,
    SetBrush(Brush),
    /// Covers the sculpted object with even faces.
    Remesh,
    /// Starts painting on the selected object, or ends it.
    TogglePainting,
    SetPaintTool(PaintTool),
    /// Makes the paint brush this many times as large.
    ResizeBrush(f32),
    SetElement(Element),
    Mesh(MeshOp),
    /// Adds the row of edges that continues each selected one.
    SelectLoop,
    ToggleSoft,
    /// Starts opening doors and windows, or ends it.
    ToggleHole,
    /// Starts spreading copies over a surface, or ends it.
    ToggleScatter,
    /// Puts copies along a line.
    Along(AlongAction),
    /// Other forms of a shape, such as a smile.
    Morph(MorphAction),
    /// Starts drawing a cut, or gives it up.
    ToggleKnife,
    /// Starts a cut at measured places, or gives it up.
    ToggleCut,
    /// Makes the cut of the knife or at the measured places.
    FinishKnife,
    BackToShape,
    ApplyModifiers,
    Repair,
    /// Largest angle that looks smooth, 0 for flat.
    Smooth(f32),
    AddModifier(Modifier),
    /// Name of a ready-made palette.
    Preset(&'static str),
    /// Ready-made surface for the selected color.
    Finish(Finish),
    /// Lays the selected shapes flat for pictures.
    Unwrap,
    RemoveUnwrap,
    /// Opens or closes the settings for baking the selection into one picture.
    ToggleBaking,
    /// Shows the flat surface next to the model, or hides it.
    ToggleUvView,
    /// Opens the settings for pictures on surfaces.
    PicturePage,
    Texture(Option<Pattern>),
    /// Asks for a picture and puts it on the selected shapes.
    TextureFile,
    /// Opens the settings of the pictures to model after.
    ReferencePage,
    /// Asks for such a picture.
    ReferenceFile(Side),
    Enter(Workspace),
    Rig(RigAction),
    Animate(AnimAction),
    Place(Part),
    Draw(Box<Draw2d>),
}

pub fn run(ed: &mut Editor, session: &mut Session, action: Action) {
    session.set_gesture(false);
    let result = perform(ed, session, action);
    ed.report(result);
}

/// Undoes or redoes a step. Copies that come back were forgotten when they went, so repeating
/// would put another one in the same place.
fn go_back(ed: &mut Editor, session: &mut Session, step: fn(&mut Session) -> bool) -> bool {
    let known: HashSet<ObjectId> = session.doc().objects().iter().map(|o| o.id).collect();
    let is_changed = step(session);
    if session.doc().objects().iter().any(|o| !known.contains(&o.id)) {
        ed.repeat = Default::default();
    }
    is_changed
}

fn perform(ed: &mut Editor, session: &mut Session, action: Action) -> Result<(), String> {
    match action {
        Action::New => ed.leave(session, Next::New),
        Action::Open => ed.leave(session, Next::Open(None)),
        Action::Quit => ed.leave(session, Next::Quit),
        Action::Save => ed.files.push(FileTask::Save(None)),
        Action::SaveAs => ed.files.push(FileTask::SaveAs(None)),
        Action::Export(format, selected) if format.is_complete() => {
            let dialog = ModelDialog::new(format, ed.camera, ed.settings.light, selected);
            ed.dialog = Some(Dialog::Model(Box::new(dialog)));
        }
        Action::Export(format, selected) => {
            let ids = selected.then(|| session.selection.clone());
            ed.files.push(FileTask::Export(format, ids));
        }
        Action::OpenPath(path) => ed.leave(session, Next::Open(Some(path))),
        Action::Example(id) => ed.leave(session, Next::Example(id)),
        Action::Tour => ed.start_tour(),
        Action::ImportKit => ed.files.push(FileTask::ImportKit(None)),
        Action::ImportModel => ed.files.push(FileTask::ImportModel(None)),
        Action::Picture => {
            ed.dialog = Some(Dialog::Picture(Box::new(PictureDialog::new(ed.camera, ed.settings.light))))
        }
        Action::Turntable => {
            let dialog = PictureDialog::turntable(ed.camera, ed.settings.light);
            ed.dialog = Some(Dialog::Picture(Box::new(dialog)));
        }
        Action::Light(light) => ed.settings.light = light,
        Action::SavePart => {
            let first = *session.selection.first().ok_or("select something first")?;
            let name = session.doc().require(first)?.name.clone();
            ed.dialog = Some(Dialog::SavePart { kit: String::new(), name });
        }
        Action::Settings => ed.dialog = Some(Dialog::Settings),
        Action::Help => ed.dialog = Some(Dialog::Help),
        Action::Search => ed.dialog = Some(Dialog::Search(Search::default())),
        // The last change of the line, not all of its copies.
        Action::Undo if ed.along.as_ref().is_some_and(|tool| tool.can_undo()) => {
            crate::along::run(ed, session, AlongAction::Undo)?
        }
        Action::Undo => {
            go_back(ed, session, Session::undo);
        }
        Action::Redo if ed.along.as_ref().is_some_and(|tool| tool.can_redo()) => {
            crate::along::run(ed, session, AlongAction::Redo)?
        }
        Action::Redo => {
            if go_back(ed, session, Session::redo) {
                // Copies that come back are finished, because the tool forgot them.
                ed.along = None;
            }
        }
        Action::Delete if ed.along.is_some() => crate::along::run(ed, session, AlongAction::Remove)?,
        // The brush has nothing that could be deleted by accident.
        Action::Delete if ed.is_weighting() => {}
        Action::Delete if ed.workspace == Workspace::Rig && ed.rigging.bone.is_some() => {
            rig::run(ed, session, RigAction::DeleteBone)?
        }
        // Keeps the model safe from a key press that was meant for its keys.
        Action::Delete if ed.workspace == Workspace::Animate => {
            if !ed.animating.keys.is_empty() {
                animation::run(ed, session, AnimAction::DeleteKeys)?;
            }
        }
        Action::Delete => delete(ed, session)?,
        Action::Duplicate => crate::repeat::duplicate(ed, session, false)?,
        Action::Repeat => crate::repeat::again(ed, session)?,
        Action::CopyLook(action) => look::run(ed, session, action)?,
        Action::Along(action) => crate::along::run(ed, session, action)?,
        Action::Link(action) => links::run(ed, session, action)?,
        Action::Copy if ed.workspace == Workspace::Animate => animation::copy(ed, session)?,
        Action::Copy => copy(ed, session)?,
        Action::Cut if ed.workspace == Workspace::Animate => {
            animation::copy(ed, session)?;
            animation::run(ed, session, AnimAction::DeleteKeys)?;
        }
        Action::Cut => {
            let ids = selected(session)?;
            copy(ed, session)?;
            session.edit(|doc| doc.delete(&ids))?;
        }
        Action::Paste(text) => {
            if ed.workspace == Workspace::Animate && animation::paste(ed, session, &text)? {
                return Ok(());
            }
            let copied = project::from_json(&text).map_err(|_| "the clipboard holds no Polyonga objects")?;
            ed.reset_modes();
            session.selection = session.edit(|doc| doc.merge(&copied))?;
            ed.prepare_to_move();
        }
        Action::Nudge(direction) => nudge(ed, session, direction)?,
        Action::Group => group(ed, session)?,
        Action::Ungroup => {
            // What is left of a copied group cannot be repeated.
            ed.repeat.forget(&session.selection);
            ungroup(session)?;
        }
        Action::Boolean(op) => {
            let [target, operands @ ..] = &session.selection[..] else { return Ok(()) };
            let (target, operands) = (*target, operands.to_vec());
            session.edit(|doc| operands.iter().try_for_each(|&o| doc.boolean(target, o, op)))?;
            session.selection = vec![target];
        }
        Action::DropToGround => drop_to_ground(ed, session)?,
        Action::Flip(axis) => flip(ed, session, axis)?,
        Action::Arrange(axis, place) => precision::arrange(ed, session, axis, place)?,
        Action::Symmetry(axis) => precision::set_symmetry(ed, session, axis),
        Action::MirrorHalf => precision::mirror_half(ed, session)?,
        Action::Smooth(angle) => set_smooth(session, angle)?,
        Action::AddModifier(modifier) => {
            let ids = objects::shapes(session)?;
            session.edit(|doc| {
                ids.iter().try_for_each(|&id| {
                    doc.get_mut(id)?.modifiers.push(ObjectModifier::Geometry(modifier.clone()));
                    Ok(())
                })
            })?;
        }
        Action::Preset(id) => session.edit(|doc| doc.palette.apply_preset(id))?,
        Action::Finish(finish) => {
            let index = usize::from(ed.active_swatch(session));
            session.edit(|doc| {
                doc.palette.swatches[index].set_finish(finish);
                Ok(())
            })?;
        }
        Action::Unwrap => texture::unwrap(ed, session)?,
        Action::RemoveUnwrap => texture::remove(session)?,
        Action::ToggleBaking => texture::toggle_baking(ed, session)?,
        Action::ToggleUvView => texture::toggle_view(ed),
        Action::PicturePage => texture::show_page(ed),
        Action::Texture(pattern) => texture::set(ed, session, pattern)?,
        Action::TextureFile => ed.files.push(FileTask::Texture(None)),
        Action::ReferencePage => crate::reference::show_page(ed, session),
        Action::ReferenceFile(side) => ed.files.push(FileTask::Reference(side, None)),
        Action::Enter(workspace) => ed.enter(workspace),
        Action::Rig(action) => rig::run(ed, session, action)?,
        Action::Animate(action) => animation::run(ed, session, action)?,
        Action::SelectAll if ed.workspace == Workspace::Animate => {
            ed.animating.keys = ed.chosen_clip(session).map_or(Vec::new(), |(_, _, clip)| clip.keys().collect());
        }
        Action::SelectAll => match &mut ed.mesh_edit {
            Some(edit) => {
                if let Some(mesh) = edit.mesh(session.doc()) {
                    edit.select_all(mesh);
                }
            }
            None => {
                // Without what is out of sight, parts of a group can be the topmost ones.
                let doc = session.doc();
                let is_free = |o: &&Arc<Object>| {
                    let is_top = o.parent.is_none_or(|p| ed.is_out_of_sight(p));
                    is_top && !doc.is_locked(o.id) && !ed.is_out_of_sight(o.id)
                };
                session.selection = doc.objects().iter().filter(is_free).map(|o| o.id).collect();
            }
        },
        Action::Choose(choice) => {
            if let Some(edit) = &mut ed.mesh_edit {
                edit.choose(session.doc(), choice);
            }
        }
        Action::ToggleAlone => crate::alone::toggle(ed, session)?,
        Action::Deselect => deselect::run(ed, session),
        Action::SetTool(tool) => ed.set_tool(tool),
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
        Action::ToggleMeshEdit => mesh::toggle(ed, session)?,
        Action::ToggleSculpt => sculpt::toggle(ed, session)?,
        Action::SetBrush(brush) => sculpt::take_brush(ed, session, brush)?,
        Action::Remesh => sculpt::remesh(ed, session)?,
        Action::TogglePainting => painting::toggle(ed, session)?,
        Action::ResizeBrush(factor) => painting::resize(ed, factor),
        Action::SetPaintTool(tool) => painting::take_tool(ed, session, tool)?,
        Action::SelectLoop => mesh::select_loop(ed, session),
        Action::ToggleSoft => mesh::toggle_soft(ed),
        Action::ToggleHole => crate::opening::toggle(ed, session)?,
        Action::ToggleScatter => crate::scatter::toggle(ed, session)?,
        Action::Morph(action) => crate::morphing::run(ed, session, action)?,
        Action::ToggleKnife => mesh::toggle_knife(ed, session),
        Action::ToggleCut => mesh::toggle_cut(ed, session)?,
        Action::FinishKnife => mesh::finish_knife(ed, session)?,
        Action::BackToShape => mesh::back_to_shape(ed, session)?,
        Action::ApplyModifiers => mesh::apply_modifiers(ed, session)?,
        Action::SetElement(element) => {
            if let Some(edit) = &mut ed.mesh_edit
                && let Some(mesh) = edit.mesh(session.doc())
            {
                edit.set_element(element, mesh);
            }
        }
        Action::Mesh(op) => mesh::run(ed, session, op)?,
        Action::Repair => crate::check::repair(ed, session)?,
        Action::Place(part) => {
            ed.enter(Workspace::Model);
            ed.mesh_edit = None;
            ed.sculpt = None;
            ed.placing = Some(Placing::new(part, &session.doc().palette)?);
        }
        Action::Draw(draw) => {
            ed.enter(Workspace::Model);
            ed.placing = None;
            ed.sculpt = None;
            ed.draw2d = Some(*draw);
        }
    }
    Ok(())
}
