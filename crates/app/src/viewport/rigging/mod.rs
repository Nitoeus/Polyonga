//! Placing bones and posing with them in the 3D view.

mod handles;
mod surface;
mod weights;

pub use weights::build as show_brush;

use super::View;
use super::drag::steps;
use super::gizmo::{Gizmo, Handle};
use super::selecting::hit;
use crate::editor::{Editor, Tool};
use crate::rigging::RigMode;
use crate::workspace::Workspace;
use eframe::egui::{CursorIcon, Modifiers, Painter, PointerButton, Pos2, Response, Ui};
use glam::{Quat, Vec3};
use handles::{Grip, Skeleton};
use polyonga_core::rig::{End, RigSpace};
use polyonga_core::{BoneId, ObjectId, Rig, Session};
use std::sync::Arc;

/// What the left mouse button drags, with the state before.
enum Drag {
    Joint {
        start: Arc<Rig>,
        grip: Grip,
        offset: Vec3,
    },
    /// The end of a bone in a pose, with the way its elbow or knee bends.
    Pull {
        grip: Grip,
        offset: Vec3,
        bend: Option<Vec3>,
    },
    /// The first bone, and the whole model with it.
    Shift {
        grip: Grip,
        offset: Vec3,
        start: Vec3,
    },
    Turn {
        bone: BoneId,
        gizmo: Gizmo,
        handle: Handle,
        from: Vec3,
        start: Quat,
    },
}

#[derive(Default)]
pub struct RigInput {
    drag: Option<Drag>,
    hovered: Option<Grip>,
    hovered_bone: Option<BoneId>,
    ring: Option<Handle>,
}

/// Rings around the start of the selected bone.
fn gizmo(ed: &Editor, skeleton: &Skeleton) -> Option<Gizmo> {
    let bone = ed.rigging.bone.filter(|_| ed.rig_mode() == RigMode::Pose)?;
    let (head, _) = skeleton.line(bone)?;
    Some(Gizmo::new(Tool::Rotate, head, Quat::IDENTITY))
}

fn is_in(ed: &Editor, session: &Session) -> Option<Skeleton> {
    let (root, rig) = if ed.workspace == Workspace::Animate { ed.shown_rig(session)? } else { ed.rig_target(session)? };
    session.doc().is_shown(root).then(|| Skeleton::new(root, rig, session.doc(), ed.rig_mode()))
}

impl RigInput {
    pub fn update(
        &mut self,
        ui: &Ui,
        response: &Response,
        view: &View,
        pos: Option<Pos2>,
        ed: &mut Editor,
        session: &mut Session,
    ) {
        let Some(skeleton) = is_in(ed, session) else { return };
        if ed.rig_mode() == RigMode::Weights {
            (self.drag, self.hovered, self.ring) = (None, None, None);
            let result = self.paint_weights(ui, response, view, ed, session, &skeleton);
            ed.report(result);
            return;
        }
        let Some(pos) = pos else {
            if !response.dragged() {
                self.end(session);
            }
            return;
        };
        let keys = ui.input(|i| i.modifiers);
        if self.drag.is_none() {
            self.look(ed, &skeleton, view, pos);
        }
        if response.drag_started_by(PointerButton::Primary) && !keys.alt {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            self.look(ed, &skeleton, view, origin);
            self.drag = self.begin(ed, &skeleton, view, origin);
        }
        if self.drag.is_some() {
            session.set_gesture(true);
            let result = self.go_on(ed, session, &skeleton, view, pos, keys);
            ed.report(result);
            if !ui.input(|i| i.pointer.primary_down()) {
                self.end(session);
            }
        } else if response.clicked() {
            self.click(ed, session, &skeleton, view, pos);
        }
        if self.drag.is_some() || self.hovered.is_some() || self.ring.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
    }

    pub fn end(&mut self, session: &mut Session) {
        if self.drag.take().is_some() {
            session.set_gesture(false);
        }
        (self.hovered, self.hovered_bone, self.ring) = (None, None, None);
    }

    fn look(&mut self, ed: &Editor, skeleton: &Skeleton, view: &View, pos: Pos2) {
        self.hovered = skeleton.grip_at(view, pos);
        let is_free = self.hovered.is_none();
        self.ring = gizmo(ed, skeleton).filter(|_| is_free).and_then(|g| g.hit(view, pos));
        self.hovered_bone = if is_free && self.ring.is_none() { skeleton.bone_at(view, pos) } else { None };
    }

    fn begin(&self, ed: &mut Editor, skeleton: &Skeleton, view: &View, pos: Pos2) -> Option<Drag> {
        if let Some(grip) = self.hovered {
            ed.rigging.bone = Some(grip.bone);
            let offset = grip.at - view.ray(pos).hit_plane(grip.at, view.camera.backward())?;
            return Some(match (ed.rig_mode(), grip.end) {
                (RigMode::Weights, _) => return None,
                (RigMode::Joints, _) => Drag::Joint { start: skeleton.rig.clone(), grip, offset },
                (RigMode::Pose, End::Tail) => Drag::Pull { grip, offset, bend: None },
                (RigMode::Pose, End::Head) => Drag::Shift { grip, offset, start: skeleton.rig.get(grip.bone)?.shift },
            });
        }
        let (gizmo, handle, bone) = (gizmo(ed, skeleton)?, self.ring?, ed.rigging.bone?);
        let from = gizmo.grab(handle, view, pos)?;
        Some(Drag::Turn { bone, gizmo, handle, from, start: skeleton.rig.get(bone)?.turn })
    }

    fn go_on(
        &mut self,
        ed: &mut Editor,
        session: &mut Session,
        skeleton: &Skeleton,
        view: &View,
        pos: Pos2,
        keys: Modifiers,
    ) -> Result<(), String> {
        let (root, space) = (skeleton.root, skeleton.space);
        let is_mirrored = ed.rigging.mirrors_pose;
        let to_plane =
            |grip: &Grip, offset: Vec3| view.ray(pos).hit_plane(grip.at, view.camera.backward()).map(|p| p + offset);
        match &mut self.drag {
            Some(Drag::Joint { start, grip, offset }) => {
                let Some(flat) = to_plane(grip, *offset) else { return Ok(()) };
                // In the middle between the front and the back, unless Ctrl keeps the depth.
                let inside = if keys.command {
                    None
                } else {
                    let place = view.project(flat).unwrap_or(pos);
                    surface::middle(&view.ray(place), flat, root, ed, session)
                };
                let to = space.from_world(inside.unwrap_or(flat)) / space.unit;
                let mut rig = Rig::clone(start);
                rig.move_joint(grip.bone, grip.end, to, ed.rigging.is_symmetric)?;
                session.edit(|doc| {
                    doc.edit_rig(root, |now| {
                        *now = rig;
                        Ok(())
                    })
                })
            }
            Some(Drag::Pull { grip, offset, bend }) => {
                let Some(to) = to_plane(grip, *offset) else { return Ok(()) };
                let (bone, target, known) = (grip.bone, space.from_world(to), *bend);
                let pull = |rig: &mut Rig| rig.pull(bone, target, space.unit, known, is_mirrored);
                *bend = Some(ed.change_pose(session, false, pull)?);
                Ok(())
            }
            Some(Drag::Shift { grip, offset, start }) => {
                let Some(to) = to_plane(grip, *offset) else { return Ok(()) };
                let shift = *start + space.from_world(to) - space.from_world(grip.at);
                let bone = grip.bone;
                ed.change_pose(session, false, |rig| rig.shift(bone, shift))
            }
            Some(Drag::Turn { bone, gizmo, handle, from, start }) => {
                let Some(to) = gizmo.grab(*handle, view, pos) else { return Ok(()) };
                let change = gizmo.change(*handle, view, *from, to, steps(ed, keys));
                let turn = turn_in_rig(&space, Quat::from_mat4(&change));
                ed.change_pose(session, false, |rig| {
                    rig.set_turn(*bone, *start, false)?;
                    rig.rotate(*bone, turn, is_mirrored)
                })
            }
            None => Ok(()),
        }
    }

    /// Selects a bone directly, or through the surface that it moves.
    fn click(&self, ed: &mut Editor, session: &mut Session, skeleton: &Skeleton, view: &View, pos: Pos2) {
        if self.ring.is_some() {
            return;
        }
        if let Some(bone) = self.hovered.map(|g| g.bone).or(self.hovered_bone) {
            ed.rigging.bone = Some(bone);
            return;
        }
        let Some(hit) = hit(view, pos, ed, session) else {
            if ed.rigging.bone.is_some() {
                ed.rigging.leave_bone();
            } else {
                session.selection.clear();
            }
            return;
        };
        let holder = session.doc().rig_of(hit.id).map(|r| r.0);
        if holder == Some(skeleton.root) {
            ed.rigging.bone = surface::bone_of(hit.id, hit.face, &skeleton.rig, ed, session);
            session.select(hit.id, false);
        } else {
            ed.rigging.leave_bone();
            let target = holder.unwrap_or_else(|| ed.seen_root(session.doc(), hit.id));
            session.select(target, false);
        }
    }

    pub fn paint(&self, painter: &Painter, view: &View, ed: &Editor, session: &Session) {
        let Some(skeleton) = is_in(ed, session) else { return };
        let theme = ed.theme();
        let is_pulled = matches!(self.drag, Some(Drag::Pull { .. } | Drag::Shift { .. }));
        if let Some(gizmo) = gizmo(ed, &skeleton).filter(|_| !is_pulled) {
            let active = match &self.drag {
                Some(Drag::Turn { handle, .. }) => Some(*handle),
                _ => self.ring,
            };
            gizmo.paint(painter, view, active, &theme);
        }
        skeleton.paint(painter, view, ed, self.hovered, self.hovered_bone);
    }
}

/// The same rotation as seen by the skeleton, which can be turned or mirrored itself.
fn turn_in_rig(space: &RigSpace, turn: Quat) -> Quat {
    let (axis, angle) = turn.to_axis_angle();
    let axis = space.to_world.inverse().transform_vector3(axis).normalize_or(Vec3::Y);
    Quat::from_axis_angle(axis, angle * space.to_world.determinant().signum())
}

/// The model that holds the bones, for the outline of a selected part.
pub fn outlined(ed: &Editor, session: &Session) -> Option<Vec<ObjectId>> {
    let (root, _) = ed.rig_target(session)?;
    // Finding the outline again for every step would take too long.
    if ed.animating.is_playing {
        return Some(Vec::new());
    }
    Some(ed.rig_part(session).filter(|&part| part != root).into_iter().collect())
}
