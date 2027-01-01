//! Arrow in the view that changes the amount of the last operation.

use super::View;
use super::gizmo::segment_distance;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::theme::Theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, vec2};
use glam::Vec3;
use polyonga_core::Session;

const REACH: f32 = 13.0;
/// Length of the arrow in points.
const LENGTH: f32 = 84.0;

#[derive(Clone, Copy)]
pub struct AmountArrow {
    /// Where the operation ends for the current amount.
    from: Vec3,
    /// Other end of the arrow.
    at: Vec3,
    /// The arrow stands behind the place, because there is no room ahead.
    is_behind: bool,
    direction: Vec3,
    /// World lengths for the amounts minus one and one.
    lengths: [f32; 2],
    pub value: f32,
    /// The value is a part of a way and shown as percent.
    pub is_part: bool,
}

impl AmountArrow {
    pub fn new(ed: &mut Editor, session: &Session, view: &View) -> Option<Self> {
        let edit = ed.mesh_edit.as_mut().filter(|e| e.knife.is_none())?;
        let world = edit.world(session.doc());
        let adjust = edit.adjust.as_mut()?;
        let grip = adjust.grip?;
        let (is_part, value) = (adjust.is_part(), *adjust.value()?.1);
        let (from, step) = grip.at(value);
        let from = world.transform_point3(from);
        let direction = world.transform_vector3(step).try_normalize()?;
        let lengths = [grip.back, grip.step].map(|way| world.transform_vector3(way).length());
        let mut at = from + direction * view.unit(from) * LENGTH;
        // On the other side when it would be out of sight or below the tools.
        let free = Rect::from_min_max(view.rect.min + vec2(20.0, 70.0), view.rect.max - vec2(20.0, 20.0));
        let is_behind = view.project(at).is_none_or(|p| !free.contains(p));
        if is_behind {
            at = from - direction * view.unit(from) * LENGTH;
        }
        Some(Self { from, at, is_behind, direction, lengths, value, is_part })
    }

    pub fn is_hit(&self, view: &View, pos: Pos2) -> bool {
        let line = view.project(self.from).zip(view.project(self.at));
        line.is_some_and(|(from, at)| segment_distance(pos, from, at) < REACH)
    }

    /// Distance along the line that belongs to a pointer position.
    fn reached(&self, view: &View, pos: Pos2) -> Option<f32> {
        let (from, to) = (view.project(self.from)?, view.project(self.at)?);
        if from.distance(to) < 16.0 {
            // The line points at the camera, so up and down have to do.
            return Some(-pos.y * view.unit(self.from));
        }
        view.ray(pos).closest_on_line(self.from, self.direction)
    }

    /// Amount after dragging the arrow from one place to another.
    pub fn drag(&self, view: &View, from: Pos2, to: Pos2) -> Option<f32> {
        let moved = self.reached(view, to)? - self.reached(view, from)?;
        let length = |amount: f32| self.lengths[usize::from(amount >= 0.0)];
        let place = self.value * length(self.value) + moved;
        Some((place / length(place) * 100.0).round() / 100.0)
    }

    pub fn paint(
        &self,
        painter: &Painter,
        view: &View,
        is_active: bool,
        theme: &Theme,
        i18n: I18n,
        rounds: Option<u32>,
    ) {
        // It points to where the amount grows, on either side.
        let ends = if self.is_behind { (self.at, self.from) } else { (self.from, self.at) };
        let (Some(from), Some(at)) = (view.project(ends.0), view.project(ends.1)) else { return };
        let color = if is_active { theme.selected } else { theme.accent };
        let way = at - from;
        // Seen from the front, the arrow is only a point.
        let way = if way.length() < 1.0 { vec2(0.0, -1.0) } else { way.normalized() };
        let side = vec2(-way.y, way.x) * if is_active { 11.0 } else { 9.5 };
        painter.line_segment([from, at], Stroke::new(if is_active { 6.0 } else { 5.0 }, color));
        painter.add(Shape::convex_polygon(vec![at + way * 18.0, at + side, at - side], color, Stroke::NONE));
        painter.circle_filled(from, 4.5, Color32::WHITE);
        let mut text = if self.is_part { format!("{:.0} %", self.value * 100.0) } else { format!("{:.2}", self.value) };
        if let Some(rounds) = rounds {
            text = format!("{text} · {} {rounds}", i18n.t("param.rounds"));
        }
        let galley = painter.layout_no_wrap(text, FontId::proportional(12.5), theme.text);
        let area = Align2::LEFT_CENTER.anchor_size(at + vec2(26.0, 0.0), galley.size());
        painter.rect_filled(area.expand2(vec2(7.0, 4.0)), 6.0, theme.panel);
        painter.galley(area.min, galley, theme.text);
    }
}

/// Changes the number of rounds with the mouse wheel, or the amount by dragging.
pub fn change(ed: &mut Editor, session: &mut Session, amount: Option<f32>, more_rounds: i32) -> bool {
    let Some(edit) = &mut ed.mesh_edit else { return false };
    let Some(adjust) = &mut edit.adjust else { return false };
    let before = adjust.op.clone();
    if let (Some(amount), Some((_, value, range))) = (amount, adjust.value()) {
        *value = amount.clamp(*range.start(), *range.end());
    }
    if let Some((rounds, range)) = adjust.rounds() {
        *rounds = rounds.saturating_add_signed(more_rounds).clamp(*range.start(), *range.end());
    }
    if adjust.op == before {
        return true;
    }
    let result = edit.readjust(session);
    if result.is_err()
        && let Some(adjust) = &mut edit.adjust
    {
        adjust.op = before;
    }
    ed.report(result).is_some()
}
