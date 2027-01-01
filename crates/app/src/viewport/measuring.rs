//! Distances and angles between clicked places.

use super::View;
use crate::theme::Theme;
use eframe::egui::{Align2, FontId, Painter, Pos2, Stroke};
use glam::Vec3;
use polyonga_core::geometry::measure::angle;

/// Clicks that make a measurement: two for a distance, the third for the angle.
const MAX_POINTS: usize = 3;

/// The next click after a complete measurement starts a new one.
pub fn add(points: &mut Vec<Vec3>, point: Vec3) {
    if points.len() == MAX_POINTS {
        points.clear();
    }
    if points.last() != Some(&point) {
        points.push(point);
    }
}

/// Small text on a quiet background.
pub fn tag(painter: &Painter, center: Pos2, text: &str, theme: &Theme) {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(12.5), theme.text);
    let area = Align2::CENTER_CENTER.anchor_size(center, galley.size());
    painter.rect_filled(area.expand2(eframe::egui::vec2(7.0, 3.0)), 6.0, theme.panel);
    painter.galley(area.min, galley, theme.text);
}

/// How far something was moved, next to where it is now.
pub fn moved(painter: &Painter, view: &View, from: Vec3, to: Vec3, has_text: bool, theme: &Theme) {
    let length = from.distance(to);
    let (Some(a), Some(b)) = (view.project(from), view.project(to)) else { return };
    if length > 5e-4 {
        painter.line_segment([a, b], Stroke::new(1.5, theme.weak));
        if has_text {
            tag(painter, b + eframe::egui::vec2(0.0, 26.0), &format!("{length:.2} m"), theme);
        }
    }
}

/// Draws the measurement, with a line to the place that the next click would add.
pub fn paint(painter: &Painter, view: &View, points: &[Vec3], next: Option<Vec3>, theme: &Theme) {
    let next = next.filter(|_| (1..MAX_POINTS).contains(&points.len()));
    let points: Vec<Vec3> = points.iter().copied().chain(next).collect();
    for pair in points.windows(2) {
        let (Some(a), Some(b)) = (view.project(pair[0]), view.project(pair[1])) else { continue };
        painter.line_segment([a, b], Stroke::new(2.0, theme.accent));
        let length = (pair[0].distance(pair[1]) * 1000.0).round() / 1000.0;
        tag(painter, a + (b - a) * 0.5, &format!("{length} m"), theme);
    }
    for at in points.iter().filter_map(|&p| view.project(p)) {
        painter.circle_filled(at, 4.0, theme.accent);
    }
    if let [a, corner, b] = points[..]
        && let Some(at) = view.project(corner)
    {
        let degrees = (angle(a, corner, b) * 10.0).round() / 10.0;
        tag(painter, at + eframe::egui::vec2(0.0, -20.0), &format!("{degrees}°"), theme);
    }
}
