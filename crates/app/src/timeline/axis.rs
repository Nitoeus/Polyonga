//! Frames along the screen.

use crate::theme::{Theme, bold};
use eframe::egui::{Align2, FontId, Painter, Rect, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, Default)]
pub struct Axis {
    pub(super) left: f32,
    pub(super) per_frame: f32,
    pub(super) first: f32,
}

impl Axis {
    pub fn x(&self, frame: f32) -> f32 {
        self.left + (frame - self.first) * self.per_frame
    }

    pub fn frame(&self, x: f32) -> f32 {
        self.first + (x - self.left) / self.per_frame.max(1e-6)
    }

    /// Frames between two numbers that do not touch each other.
    pub(super) fn step(&self) -> u32 {
        let steps = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200, 3000];
        steps.into_iter().find(|&s| s as f32 * self.per_frame >= 40.0).unwrap_or(6000)
    }

    /// Frames with a number between both ends of the screen.
    pub(super) fn marks(&self, right: f32) -> impl Iterator<Item = u32> {
        let (step, end) = (self.step(), self.frame(right) + 0.01);
        let first = (self.first.max(0.0) as u32).div_ceil(step);
        (first..).map(move |i| i * step).take_while(move |&f| f as f32 <= end)
    }
}

pub(super) fn paint_ruler(painter: &Painter, ruler: Rect, track: Rect, axis: &Axis, theme: &Theme, length: u32) {
    let area = Rect::from_x_y_ranges(track.left() - 8.0..=track.right() + 14.0, ruler.y_range());
    painter.rect_filled(area.shrink2(vec2(0.0, 2.0)), 5.0, theme.field);
    for frame in axis.marks(track.right()) {
        let x = axis.x(frame as f32);
        let color = if frame > length { theme.weak.gamma_multiply(0.4) } else { theme.weak };
        painter.text(pos2(x, ruler.center().y), Align2::CENTER_CENTER, frame, FontId::proportional(11.0), color);
    }
}

pub(super) fn paint_playhead(painter: &Painter, area: Rect, track: Rect, axis: &Axis, theme: &Theme, frame: f32) {
    let x = axis.x(frame);
    if x < track.left() - 1.0 || x > track.right() + 1.0 {
        return;
    }
    painter.vline(x, area.top() + 20.0..=area.bottom(), Stroke::new(2.0, theme.accent));
    let number = painter.layout_no_wrap(format!("{}", frame.round()), bold(11.0), theme.on_accent);
    let size = number.size() + vec2(10.0, 4.0);
    let flag = Rect::from_center_size(pos2(x, area.top() + 12.0), size);
    painter.rect_filled(flag, 5.0, theme.accent);
    painter.galley(flag.min + vec2(5.0, 2.0), number, theme.on_accent);
}
