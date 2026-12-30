//! The weight brush in the 3D view.

use super::handles::Skeleton;
use super::{RigInput, surface};
use crate::editor::Editor;
use crate::viewport::overlay::Overlay;
use crate::viewport::selecting::hit;
use crate::viewport::{View, sculpting};
use crate::weighting::{Stroke, Under};
use crate::widgets::AXIS_COLORS;
use eframe::egui::{CursorIcon, Pos2, Response, Ui};
use glam::Mat4;
use polyonga_core::Session;
use polyonga_core::geometry::rig::WeightSpot;

/// Points on the screen between two looks at the surface below a stroke.
const STEP: f32 = 8.0;

impl RigInput {
    pub(super) fn paint_weights(
        &mut self,
        ui: &Ui,
        response: &Response,
        view: &View,
        ed: &mut Editor,
        session: &mut Session,
        skeleton: &Skeleton,
    ) -> Result<(), String> {
        let pos = response.hover_pos().or_else(|| response.interact_pointer_pos());
        let (pressed, down, keys) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers));
        let inside = pos.filter(|_| response.contains_pointer());
        let picks = keys.alt || ed.rigging.bone.is_none();
        self.hovered_bone = None;
        if ed.weighting.stroke.is_none() {
            ed.weighting.under = inside.and_then(|pos| under(view, pos, ed, session));
            self.hovered_bone = inside.filter(|_| picks).and_then(|pos| skeleton.bone_at(view, pos));
        }
        if ed.weighting.stroke.is_some() {
            if let Some(pos) = pos {
                go_on(view, pos, ed, session, skeleton)?;
            }
            if !down {
                ed.finish_weights(session)?;
            }
        } else if response.clicked() && (picks || ed.weighting.under.is_none()) {
            self.pick(view, pos, ed, session, skeleton);
        } else if let (true, true, false, Some(pos)) = (pressed, response.is_pointer_button_down_on(), picks, pos) {
            begin(pos, ed, skeleton, keys.command, keys.shift)?;
        }
        if ed.weighting.under.is_some() {
            ui.ctx().set_cursor_icon(if picks { CursorIcon::PointingHand } else { CursorIcon::Crosshair });
        }
        Ok(())
    }

    /// Chooses the bone below the pointer, or the one that moves the surface there the most.
    fn pick(&mut self, view: &View, pos: Option<Pos2>, ed: &mut Editor, session: &mut Session, skeleton: &Skeleton) {
        let on_surface = ed.weighting.under;
        if let Some(bone) = self.hovered_bone {
            ed.rigging.bone = Some(bone);
        } else if let Some(Under { id, face, .. }) = on_surface {
            ed.rigging.bone = surface::bone_of(id, face, &skeleton.rig, ed, session);
        } else if let Some(pos) = pos.filter(|&pos| hit(view, pos, ed, session).is_some()) {
            // Another model.
            self.click(ed, session, skeleton, view, pos);
        }
    }
}

/// The closest place of the model that can be painted.
fn under(view: &View, pos: Pos2, ed: &mut Editor, session: &Session) -> Option<Under> {
    let ids: Vec<_> = ed.weighting.body.as_ref()?.painter.parts().collect();
    let ray = view.ray(pos);
    let hits = ed.scene(session).iter().filter(|i| ids.contains(&i.id)).filter_map(|part| {
        let to_local = part.world.inverse();
        let (origin, dir) = (to_local.transform_point3(ray.origin), to_local.transform_vector3(ray.dir));
        let (distance, face) = part.mesh.tree().hit(origin, dir)?;
        Some((distance, face, origin + dir * distance, part))
    });
    let (distance, face, local, part) = hits.min_by(|a, b| a.0.total_cmp(&b.0))?;
    let part = part.clone();
    let normal = part.world.inverse().transpose().transform_vector3(part.mesh.mesh.face_normal(face));
    let spot = ed.weighting.body.as_ref()?.painter.spot(part.id, &part.mesh, face, local)?;
    Some(Under { id: part.id, face, spot, place: ray.origin + ray.dir * distance, normal })
}

fn begin(pos: Pos2, ed: &mut Editor, skeleton: &Skeleton, is_opposite: bool, is_smooth: bool) -> Result<(), String> {
    let (Some(under), Some(bone)) = (ed.weighting.under, ed.rigging.bone) else { return Ok(()) };
    let settings = ed.weighting.settings(bone, is_opposite, is_smooth);
    ed.weighting.stroke = Some(Stroke { settings, last: Some(under.spot), pointer: pos });
    ed.weighting.touch(skeleton.space.unit, &under.spot, &under.spot)
}

fn go_on(view: &View, pos: Pos2, ed: &mut Editor, session: &Session, skeleton: &Skeleton) -> Result<(), String> {
    let Some((pointer, mut last, radius)) =
        ed.weighting.stroke.as_ref().map(|s| (s.pointer, s.last, s.settings.radius))
    else {
        return Ok(());
    };
    let count = ((pos - pointer).length() / STEP).ceil().min(64.0) as usize;
    for i in 1..=count {
        let found = under(view, pointer.lerp(pos, i as f32 / count as f32), ed, session);
        if let Some(to) = found {
            // A way over a gap or to another limb would cut through the model.
            let reach = radius * 2.0 + view.unit(to.place) * STEP * 4.0;
            let is_near = |from: &WeightSpot| from.place.distance(to.spot.place) < reach;
            ed.weighting.touch(skeleton.space.unit, &last.filter(is_near).unwrap_or(to.spot), &to.spot)?;
            ed.weighting.under = found;
        }
        last = found.map(|f| f.spot);
    }
    if let Some(stroke) = &mut ed.weighting.stroke {
        (stroke.last, stroke.pointer) = (last, pos);
    }
    Ok(())
}

/// Rings around what the brush reaches.
pub fn build(out: &mut Overlay, ed: &Editor, session: &Session) {
    let weighting = &ed.weighting;
    let Some((root, rig)) = ed.rig_target(session).filter(|_| ed.rigging.bone.is_some()) else { return };
    let Some(under) = weighting.under else { return };
    // In a pose the other side is somewhere else.
    if weighting.is_symmetric && !rig.is_posed() {
        let space = session.doc().rig_space(root);
        let other = rig.mirrored(under.spot.place / space.unit) * space.unit;
        let normal = space.to_world.inverse().transform_vector3(under.normal);
        let normal = space.to_world.transform_vector3(normal.with_x(-normal.x));
        let place = space.to_world.transform_point3(other);
        sculpting::ring(out, Mat4::IDENTITY, place, normal, weighting.radius, AXIS_COLORS[0]);
    }
    sculpting::ring(out, Mat4::IDENTITY, under.place, under.normal, weighting.radius, ed.theme().accent);
}
