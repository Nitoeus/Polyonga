//! Handles for moving, rotating and scaling the selection.

use super::View;
use crate::editor::Tool;
use crate::theme::Theme;
use crate::widgets::AXIS_COLORS;
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, vec2};
use glam::{Mat4, Quat, Vec3};
use polyonga_render::Ray;

/// Length of the handles in points.
const SIZE: f32 = 92.0;
const REACH: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Along one axis, or turning around it.
    Axis(usize),
    /// Moving in the plane across an axis.
    Plane(usize),
    /// Scaling in all directions, or moving freely as seen on the screen.
    Center,
}

#[derive(Clone, Copy)]
pub struct Gizmo {
    pub tool: Tool,
    pub origin: Vec3,
    /// Directions of the handles. Scaling follows the object, the rest follows the world.
    pub axes: [Vec3; 3],
    /// The middle moves in all directions.
    pub is_free: bool,
}

/// Snap steps; `None` moves freely.
#[derive(Clone, Copy, Default)]
pub struct Steps {
    pub length: Option<f32>,
    pub angle: Option<f32>,
    pub factor: Option<f32>,
}

fn snap(value: f32, step: Option<f32>) -> f32 {
    step.filter(|s| *s > 0.0).map_or(value, |s| (value / s).round() * s)
}

impl Gizmo {
    pub fn new(tool: Tool, origin: Vec3, rotation: Quat) -> Self {
        let rotation = if tool == Tool::Scale { rotation } else { Quat::IDENTITY };
        Self { tool, origin, axes: [Vec3::X, Vec3::Y, Vec3::Z].map(|a| rotation * a), is_free: false }
    }

    fn has_center(&self) -> bool {
        self.tool == Tool::Scale || (self.tool == Tool::Move && self.is_free)
    }

    /// Directions a handle moves along; none when it can go anywhere.
    pub fn ways(&self, handle: Handle) -> Vec<Vec3> {
        match handle {
            Handle::Axis(a) => vec![self.axes[a]],
            Handle::Plane(a) => vec![self.axes[(a + 1) % 3], self.axes[(a + 2) % 3]],
            Handle::Center => Vec::new(),
        }
    }

    fn length(&self, view: &View) -> f32 {
        view.unit(self.origin) * SIZE
    }

    fn tip(&self, view: &View, axis: usize) -> Vec3 {
        self.origin + self.axes[axis] * self.length(view)
    }

    fn plane_corners(&self, view: &View, axis: usize) -> [Vec3; 4] {
        let (u, v) = (self.axes[(axis + 1) % 3], self.axes[(axis + 2) % 3]);
        let (near, far) = (self.length(view) * 0.28, self.length(view) * 0.5);
        [(near, near), (far, near), (far, far), (near, far)].map(|(a, b)| self.origin + u * a + v * b)
    }

    fn ring(&self, view: &View, axis: usize) -> Vec<Pos2> {
        let (u, v) = (self.axes[(axis + 1) % 3], self.axes[(axis + 2) % 3]);
        let radius = self.length(view) * 0.9;
        let toward_eye = view.camera.backward();
        let points = (0..=64).filter_map(|i| {
            let (sin, cos) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
            let offset = u * cos + v * sin;
            // Only the front half can be grabbed, which keeps the rings readable.
            (offset.dot(toward_eye) > -0.05).then(|| view.project(self.origin + offset * radius)).flatten()
        });
        points.collect()
    }

    pub fn hit(&self, view: &View, pos: Pos2) -> Option<Handle> {
        let center = view.project(self.origin)?;
        match self.tool {
            Tool::Rotate => {
                let near = |axis: &usize| {
                    let ring = self.ring(view, *axis);
                    ring.windows(2).any(|w| w[0].distance(w[1]) < 40.0 && segment_distance(pos, w[0], w[1]) < REACH)
                };
                (0..3).find(near).map(Handle::Axis)
            }
            Tool::Move | Tool::Scale => {
                if self.has_center() && pos.distance(center) < REACH * 1.4 {
                    return Some(Handle::Center);
                }
                if self.tool == Tool::Move {
                    let inside = |axis: &usize| {
                        let corners = self.plane_corners(view, *axis).map(|c| view.project(c));
                        let corners: Vec<Pos2> = corners.into_iter().flatten().collect();
                        corners.len() == 4 && polygon_contains(&corners, pos)
                    };
                    if let Some(axis) = (0..3).find(inside) {
                        return Some(Handle::Plane(axis));
                    }
                }
                let distance = |axis: usize| {
                    let tip = view.project(self.tip(view, axis))?;
                    // An axis that points at the camera is too short to grab.
                    (tip.distance(center) > 12.0).then(|| segment_distance(pos, center, tip))
                };
                let candidates = (0..3).filter_map(|a| Some((a, distance(a)?))).filter(|(_, d)| *d < REACH);
                candidates.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(a, _)| Handle::Axis(a))
            }
            _ => None,
        }
    }

    pub fn paint(&self, painter: &Painter, view: &View, active: Option<Handle>, theme: &Theme) {
        let Some(center) = view.project(self.origin) else { return };
        let color = |handle: Handle, axis: usize| {
            if active == Some(handle) { theme.selected } else { AXIS_COLORS[axis] }
        };
        for axis in 0..3 {
            let handle = Handle::Axis(axis);
            let stroke = Stroke::new(if active == Some(handle) { 4.0 } else { 2.6 }, color(handle, axis));
            if self.tool == Tool::Rotate {
                for pair in self.ring(view, axis).windows(2).filter(|w| w[0].distance(w[1]) < 40.0) {
                    painter.line_segment([pair[0], pair[1]], stroke);
                }
                continue;
            }
            let Some(tip) = view.project(self.tip(view, axis)) else { continue };
            painter.line_segment([center, tip], stroke);
            if self.tool == Tool::Scale {
                painter.rect_filled(eframe::egui::Rect::from_center_size(tip, vec2(11.0, 11.0)), 2.0, stroke.color);
            } else {
                let dir = (tip - center).normalized();
                let side = vec2(-dir.y, dir.x) * 5.5;
                let points = vec![tip + dir * 13.0, tip + side, tip - side];
                painter.add(Shape::convex_polygon(points, stroke.color, Stroke::NONE));
                let handle = Handle::Plane(axis);
                let corners = self.plane_corners(view, axis).map(|c| view.project(c));
                let corners: Vec<Pos2> = corners.into_iter().flatten().collect();
                if corners.len() == 4 {
                    let fill = color(handle, axis).gamma_multiply(if active == Some(handle) { 0.85 } else { 0.45 });
                    painter.add(Shape::convex_polygon(corners, fill, Stroke::NONE));
                }
            }
        }
        if self.has_center() {
            let fill = if active == Some(Handle::Center) { theme.selected } else { Color32::WHITE };
            painter.circle_filled(center, 7.0, fill);
        } else {
            painter.circle_filled(center, 3.5, Color32::WHITE);
        }
    }

    /// Position on the handle that belongs to a mouse ray; compare two of them to get
    /// the movement.
    pub fn grab(&self, handle: Handle, view: &View, pos: Pos2) -> Option<Vec3> {
        let ray: Ray = view.ray(pos);
        match (self.tool, handle) {
            (Tool::Rotate, Handle::Axis(a)) | (_, Handle::Plane(a)) => ray.hit_plane(self.origin, self.axes[a]),
            (_, Handle::Axis(a)) => Some(self.origin + self.axes[a] * ray.closest_on_line(self.origin, self.axes[a])?),
            (Tool::Move, Handle::Center) => ray.hit_plane(self.origin, view.camera.backward()),
            (_, Handle::Center) => {
                let up = view.project(self.origin)?.y - pos.y;
                Some(self.origin + Vec3::Y * up * view.unit(self.origin))
            }
        }
    }

    fn about(&self, change: Mat4) -> Mat4 {
        Mat4::from_translation(self.origin) * change * Mat4::from_translation(-self.origin)
    }

    /// Turns around an axis of the handles.
    pub fn turned(&self, axis: usize, angle: f32) -> Mat4 {
        self.about(Mat4::from_axis_angle(self.axes[axis], angle))
    }

    /// Scales along the axes of the handles.
    pub fn scaled(&self, scale: Vec3) -> Mat4 {
        let frame = Mat4::from_mat3(glam::Mat3::from_cols_array_2d(&self.axes.map(|a| a.to_array())));
        self.about(frame * Mat4::from_scale(scale) * frame.transpose())
    }

    /// World-space change between two grabbed positions.
    pub fn change(&self, handle: Handle, view: &View, from: Vec3, to: Vec3, steps: Steps) -> Mat4 {
        match (self.tool, handle) {
            (Tool::Rotate, Handle::Axis(a)) => {
                let (axis, from, to) = (self.axes[a], from - self.origin, to - self.origin);
                let angle = from.cross(to).dot(axis).atan2(from.dot(to));
                let angle = snap(angle.to_degrees(), steps.angle).to_radians();
                self.turned(a, angle)
            }
            (Tool::Scale, handle) => {
                let length = self.length(view);
                let factor = |distance: f32| snap(1.0 + distance / length, steps.factor).max(0.05);
                let scale = match handle {
                    Handle::Axis(a) => {
                        let mut scale = Vec3::ONE;
                        scale[a] = factor((to - from).dot(self.axes[a]));
                        scale
                    }
                    _ => Vec3::splat(factor((to - from).y)),
                };
                self.scaled(scale)
            }
            _ => {
                let offset = to - from;
                let axes = self.axes.map(|a| a * snap(offset.dot(a), steps.length));
                Mat4::from_translation(axes.into_iter().sum())
            }
        }
    }
}

pub fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn polygon_contains(corners: &[Pos2], p: Pos2) -> bool {
    let mut inside = false;
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}
