//! Shows where the other side of a symmetric mesh is.

use super::View;
use super::overlay::Overlay;
use crate::mesh_edit::MeshEdit;
use crate::theme::{Theme, line_color};
use crate::widgets::AXIS_COLORS;
use eframe::egui::{Shape, Stroke};
use glam::{Mat4, Vec3};
use polyonga_core::Instance;
use polyonga_core::geometry::{Bounds, Plane};
use polyonga_render::Line;

/// Rings for more points than this would only hide the model.
const MAX_RINGS: usize = 300;
const DASHES: usize = 24;

pub fn build(out: &mut Overlay, edit: &mut MeshEdit, instance: &Instance, view: &View, theme: &Theme) {
    let Some(plane) = edit.symmetry else { return };
    let mesh = &instance.mesh.mesh;
    let color = AXIS_COLORS[plane.axis as usize];
    let at = |p: Vec3| instance.world.transform_point3(p);
    frame(out, plane, mesh.bounds(), instance.world);
    let selected = edit.touched(mesh);
    let twins = edit.twins(mesh);
    let others = selected.iter().filter_map(|&v| twins.get(v as usize).copied().flatten());
    for other in others.filter(|v| selected.binary_search(v).is_err()).take(MAX_RINGS) {
        if let Some(at) = view.project(at(mesh.positions[other as usize])) {
            out.shapes.push(Shape::circle_stroke(at, 7.0, Stroke::new(2.0, color)));
        }
    }
    let alone = twins.iter().enumerate().filter(|(_, twin)| twin.is_none());
    out.lines_on_top.extend(alone.map(|(v, _)| {
        let at = at(mesh.positions[v]);
        Line { a: at, b: at, color: line_color(theme.danger, 1.0), width: 7.0 }
    }));
}

/// Dashed lines around the plane where one side meets the other.
pub fn frame(out: &mut Overlay, plane: Plane, bounds: Bounds, world: Mat4) {
    if bounds.is_empty() {
        return;
    }
    let color = AXIS_COLORS[plane.axis as usize];
    let edge = Vec3::splat(bounds.size().max_element() * 0.08);
    let (low, high) = (bounds.min - edge, bounds.max + edge);
    let (u, v) = ((plane.axis as usize + 1) % 3, (plane.axis as usize + 2) % 3);
    let corner = |(right, up): (bool, bool)| {
        let mut p = plane.axis.vec() * plane.at;
        p[u] = if right { high[u] } else { low[u] };
        p[v] = if up { high[v] } else { low[v] };
        world.transform_point3(p)
    };
    let corners = [(false, false), (true, false), (true, true), (false, true)].map(corner);
    for i in 0..4 {
        let (from, to) = (corners[i], corners[(i + 1) % 4]);
        for n in 0..DASHES {
            let part = |n: f32| from.lerp(to, n / DASHES as f32);
            let line = |alpha: f32| Line {
                a: part(n as f32),
                b: part(n as f32 + 0.55),
                color: line_color(color, alpha),
                width: 2.0,
            };
            out.lines.push(line(1.0));
            out.lines_on_top.push(line(0.35));
        }
    }
}
