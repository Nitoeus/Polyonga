//! Bones as they appear on the screen, and what of them can be grabbed.

use super::View;
use crate::editor::Editor;
use crate::rigging::RigMode;
use crate::viewport::gizmo::segment_distance;
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, vec2};
use glam::Vec3;
use polyonga_core::rig::{End, Pull, RigSpace};
use polyonga_core::{BoneId, Document, ObjectId, Rig};
use std::sync::Arc;

/// Distances in points in which something is grabbed.
const NEAR_GRIP: f32 = 10.0;
const NEAR_BONE: f32 = 6.0;

/// The end of a bone that can be dragged.
#[derive(Clone, Copy, PartialEq)]
pub struct Grip {
    pub bone: BoneId,
    pub end: End,
    /// Place in the world.
    pub at: Vec3,
}

pub struct Skeleton {
    pub root: ObjectId,
    pub rig: Arc<Rig>,
    pub space: RigSpace,
    /// Both ends of every bone in the world.
    lines: Vec<(BoneId, Vec3, Vec3)>,
    grips: Vec<Grip>,
}

impl Skeleton {
    pub fn new(root: ObjectId, rig: Arc<Rig>, doc: &Document, mode: RigMode) -> Self {
        let space = doc.rig_space(root);
        let is_pose = mode != RigMode::Joints;
        let segments = if is_pose { rig.posed(space.unit) } else { rig.segments(space.unit) };
        let world = |p: Vec3| space.to_world.transform_point3(p);
        let lines: Vec<_> =
            rig.bones().iter().zip(segments).map(|(b, s)| (b.id, world(s.head), world(s.tail))).collect();
        let mut grips = Vec::new();
        // The brush takes nothing by its ends.
        let grabbed = if mode == RigMode::Weights { &[] } else { rig.bones() };
        for (bone, &(id, head, tail)) in grabbed.iter().zip(&lines) {
            // Starts that meet the end of the parent move with it.
            let above = bone.parent.and_then(|p| rig.get(p));
            let is_free = above.is_none_or(|p| p.tail.distance(bone.head) > p.tail.distance(p.head) * 1e-3);
            if above.is_none() || (is_free && !is_pose) {
                grips.push(Grip { bone: id, end: End::Head, at: head });
            }
            grips.push(Grip { bone: id, end: End::Tail, at: tail });
        }
        Self { root, rig, space, lines, grips }
    }

    pub fn line(&self, bone: BoneId) -> Option<(Vec3, Vec3)> {
        self.lines.iter().find(|l| l.0 == bone).map(|&(_, head, tail)| (head, tail))
    }

    /// The closest end on the screen; the one in front when several lie on top of each other.
    pub fn grip_at(&self, view: &View, pos: Pos2) -> Option<Grip> {
        let near = |grip: &Grip| {
            let distance = view.project(grip.at)?.distance(pos);
            let depth = -(grip.at.dot(view.camera.backward()));
            (distance < NEAR_GRIP).then_some(((distance / 3.0).round(), depth, *grip))
        };
        let found = self.grips.iter().filter_map(near);
        found.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|f| f.2)
    }

    pub fn bone_at(&self, view: &View, pos: Pos2) -> Option<BoneId> {
        let near = |&(id, head, tail): &(BoneId, Vec3, Vec3)| {
            let distance = segment_distance(pos, view.project(head)?, view.project(tail)?);
            (distance < NEAR_BONE).then_some((distance, id))
        };
        self.lines.iter().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|f| f.1)
    }

    pub fn paint(&self, painter: &Painter, view: &View, ed: &Editor, grip: Option<Grip>, bone: Option<BoneId>) {
        let theme = ed.theme();
        let (rigging, mode) = (&ed.rigging, ed.rig_mode());
        let is_twin_used = match mode {
            RigMode::Joints => rigging.is_symmetric,
            RigMode::Pose => rigging.mirrors_pose,
            RigMode::Weights => ed.weighting.is_symmetric,
        };
        // The colors below should stay visible.
        let others = if mode == RigMode::Weights { 0.35 } else { 0.8 };
        let twin = rigging.bone.filter(|_| is_twin_used).and_then(|b| self.rig.twin(b)).map(|b| b.id);
        let shade = Stroke::new(1.0, Color32::from_black_alpha(110));
        for &(id, head, tail) in &self.lines {
            let (Some(from), Some(to)) = (view.project(head), view.project(tail)) else { continue };
            let color = match id {
                _ if rigging.bone == Some(id) => theme.selected,
                _ if bone == Some(id) => Color32::WHITE,
                _ if twin == Some(id) => theme.selected.gamma_multiply(0.6),
                _ => theme.accent.gamma_multiply(others),
            };
            let along = to - from;
            if along.length() < 3.0 {
                continue;
            }
            let side = vec2(-along.y, along.x).normalized() * (along.length() * 0.1).clamp(2.5, 6.0);
            let wide = from + along * 0.2;
            painter.add(Shape::convex_polygon(vec![from, wide + side, to, wide - side], color, shade));
        }
        for one in &self.grips {
            let Some(at) = view.project(one.at) else { continue };
            let is_hovered = grip.is_some_and(|g| (g.bone, g.end) == (one.bone, one.end));
            // Hands and feet pull the whole limb along.
            let reaches = mode == RigMode::Pose && one.end == End::Tail && self.rig.pull_of(one.bone) == Pull::Reach;
            let radius = if reaches { 6.5 } else { 4.5 } + if is_hovered { 1.5 } else { 0.0 };
            let fill = if is_hovered { theme.selected } else { Color32::WHITE };
            painter.circle(at, radius, fill, Stroke::new(if reaches { 3.0 } else { 2.0 }, theme.accent));
        }
    }
}
