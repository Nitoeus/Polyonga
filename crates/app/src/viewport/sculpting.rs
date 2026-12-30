//! Brushes in the 3D view.

use super::overlay::Overlay;
use super::{View, mirror};
use crate::sculpt::{Sculpt, Stroke};
use crate::theme::{Theme, line_color};
use crate::widgets::AXIS_COLORS;
use eframe::egui::{Color32, CursorIcon, Modifiers, Pos2, Response, Ui};
use glam::{Mat4, Vec3};
use polyonga_core::geometry::Brush;
use polyonga_core::geometry::sculpt::Settings;
use polyonga_core::{Evaluator, Session};
use polyonga_render::Line;

/// Points on the screen between two looks at the surface below a stroke.
const STEP: f32 = 10.0;
const RING: usize = 56;

pub fn update(
    ui: &Ui,
    response: &Response,
    view: &View,
    pos: Option<Pos2>,
    sculpt: &mut Sculpt,
    session: &mut Session,
    evaluator: &mut Evaluator,
) -> Result<(), String> {
    let (pressed, down, keys) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers));
    if let Some(pos) = pos {
        if pressed && response.is_pointer_button_down_on() && !keys.alt {
            sculpt.begin(view, pos, keys);
        } else if sculpt.stroke.is_some() {
            sculpt.go_on(view, pos);
        }
    }
    if sculpt.stroke.is_some() {
        sculpt.body.note_changes();
        if !down {
            sculpt.finish(session, evaluator)?;
        }
    }
    if sculpt.stroke.is_none() {
        sculpt.under = pos.filter(|_| response.contains_pointer()).and_then(|pos| sculpt.hit(view, pos));
    }
    if sculpt.under.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    Ok(())
}

impl Sculpt {
    fn hit(&mut self, view: &View, pos: Pos2) -> Option<(Vec3, Vec3)> {
        let (ray, to_local) = (view.ray(pos), self.body.world.inverse());
        self.body.sculptor.hit(to_local.transform_point3(ray.origin), to_local.transform_vector3(ray.dir))
    }

    fn begin(&mut self, view: &View, pos: Pos2, keys: Modifiers) {
        let Some(place) = self.hit(view, pos) else { return };
        let brush = if keys.shift { Brush::Smooth } else { self.brush };
        let (radius, strength, plane) = (self.radius, self.strength, self.symmetry);
        let settings = Settings { brush, radius, strength, invert: keys.command, plane };
        self.stroke = Some(if brush == Brush::Grab {
            self.body.sculptor.grab(&settings, place.0);
            Stroke::Grab { settings, from: self.body.world.transform_point3(place.0), place }
        } else {
            self.body.sculptor.touch(&settings, place.0, place.1);
            Stroke::Touch { settings, last: Some(place), pointer: pos }
        });
        self.under = Some(place);
    }

    fn go_on(&mut self, view: &View, pos: Pos2) {
        match self.stroke.take() {
            Some(Stroke::Grab { settings, from, place }) => {
                if let Some(to) = view.ray(pos).hit_plane(from, view.camera.backward()) {
                    let offset = self.body.world.inverse().transform_vector3(to - from);
                    self.body.sculptor.drag(&settings, offset);
                    self.under = Some((place.0 + offset * (settings.strength * 2.0).min(1.0), place.1));
                }
                self.stroke = Some(Stroke::Grab { settings, from, place });
            }
            Some(Stroke::Touch { settings, mut last, pointer }) => {
                let count = ((pos - pointer).length() / STEP).ceil().min(64.0) as usize;
                // All places first, because finding one is slow right after a touch.
                let path: Vec<_> =
                    (1..=count).map(|i| self.hit(view, pointer.lerp(pos, i as f32 / count as f32))).collect();
                for place in path {
                    let sculptor = &mut self.body.sculptor;
                    last = match (last, place) {
                        (Some(from), Some(to)) => Some(sculptor.stroke(&settings, from, to)),
                        (None, Some(to)) => {
                            sculptor.touch(&settings, to.0, to.1);
                            Some(to)
                        }
                        (_, None) => None,
                    };
                    self.under = place.or(self.under);
                }
                self.stroke = Some(Stroke::Touch { settings, last, pointer: pos });
            }
            None => {}
        }
    }
}

/// Rings around what the brush reaches, and the line of symmetry.
pub fn build(out: &mut Overlay, sculpt: &Sculpt, theme: &Theme) {
    let world = sculpt.body.world;
    if let Some(plane) = sculpt.symmetry {
        mirror::frame(out, plane, sculpt.body.shown.mesh.bounds(), world);
    }
    let Some((place, normal)) = sculpt.under else { return };
    if let Some(plane) = sculpt.symmetry {
        let axis = plane.axis.vec();
        let mirrored = normal - axis * (2.0 * axis.dot(normal));
        ring(out, world, plane.mirror(place), mirrored, sculpt.radius, AXIS_COLORS[plane.axis as usize]);
    }
    ring(out, world, place, normal, sculpt.radius, theme.accent);
}

/// What a brush reaches around a place of an object.
pub(super) fn ring(out: &mut Overlay, world: Mat4, place: Vec3, normal: Vec3, radius: f32, color: Color32) {
    let center = world.transform_point3(place);
    let normal = world.inverse().transpose().transform_vector3(normal).normalize_or(Vec3::Y);
    let (u, v) = normal.any_orthonormal_pair();
    let at = |i: usize| {
        let (sin, cos) = (i as f32 / RING as f32 * std::f32::consts::TAU).sin_cos();
        center + (u * cos + v * sin) * radius
    };
    let line = |a: Vec3, b: Vec3, width: f32| Line { a, b, color: line_color(color, 1.0), width };
    if radius > 0.0 {
        out.lines_on_top.extend((0..RING).map(|i| line(at(i), at(i + 1), 2.0)));
    }
    out.lines_on_top.push(line(center, center, 5.0));
}
