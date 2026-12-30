//! Ball in the view that changes the amount of the last operation.

use super::View;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::mesh_edit::Grip;
use crate::theme::Theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, vec2};
use glam::Vec3;
use polyonga_core::Session;

const REACH: f32 = 14.0;
/// Distance of the ball in points, and the one beyond the arrows of the move tool.
const GAP: f32 = 46.0;
const FAR_GAP: f32 = 128.0;

#[derive(Clone, Copy)]
pub struct Ball {
    /// Where the operation ends for the current amount.
    from: Vec3,
    at: Vec3,
    direction: Vec3,
    /// World length for the amount one.
    length: f32,
    value: f32,
}

impl Ball {
    pub fn new(ed: &mut Editor, session: &Session, view: &View, has_gizmo: bool) -> Option<Self> {
        let edit = ed.mesh_edit.as_mut().filter(|e| e.knife.is_none())?;
        let world = edit.world(session.doc());
        let adjust = edit.adjust.as_mut()?;
        let Grip { base, step } = adjust.grip?;
        let value = *adjust.value()?.1;
        let from = world.transform_point3(base + step * value);
        let step = world.transform_vector3(step);
        let direction = step.try_normalize()?;
        let mut at = from + direction * view.unit(from) * if has_gizmo { FAR_GAP } else { GAP };
        // On the other side when it would be out of sight or below the tools.
        let free = Rect::from_min_max(view.rect.min + vec2(20.0, 70.0), view.rect.max - vec2(20.0, 20.0));
        if view.project(at).is_none_or(|p| !free.contains(p)) {
            at = from - direction * view.unit(from) * GAP;
        }
        Some(Self { from, at, direction, length: step.length(), value })
    }

    pub fn is_hit(&self, view: &View, pos: Pos2) -> bool {
        view.project(self.at).is_some_and(|p| p.distance(pos) < REACH)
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

    /// Amount after dragging the ball from one place to another.
    pub fn drag(&self, view: &View, from: Pos2, to: Pos2) -> Option<f32> {
        let moved = self.reached(view, to)? - self.reached(view, from)?;
        Some(((self.value + moved / self.length) * 100.0).round() / 100.0)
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
        let (Some(from), Some(at)) = (view.project(self.from), view.project(self.at)) else { return };
        let color = if is_active { theme.selected } else { theme.accent };
        painter.line_segment([from, at], Stroke::new(2.6, color));
        painter.circle_filled(at, if is_active { 9.0 } else { 7.5 }, color);
        painter.circle_filled(at, 2.5, Color32::WHITE);
        let mut text = format!("{:.2}", self.value);
        if let Some(rounds) = rounds {
            text = format!("{text} · {} {rounds}", i18n.t("param.rounds"));
        }
        let galley = painter.layout_no_wrap(text, FontId::proportional(12.5), theme.text);
        let area = Align2::LEFT_CENTER.anchor_size(at + vec2(22.0, 0.0), galley.size());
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
