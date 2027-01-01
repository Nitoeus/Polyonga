//! The measured cut in the 3D view: its lines, its distances and clicks that place it.

use super::View;
use super::measuring::tag;
use super::overlay::Overlay;
use crate::editor::Editor;
use crate::mesh_edit::Extent;
use crate::theme::{Theme, line_color};
use eframe::egui::{Painter, Pos2, Stroke, vec2};
use glam::Vec3;
use polyonga_core::{Instance, Session};
use polyonga_render::Line;
use polyonga_render::pick::pick_instance;

/// Distances that get a text; more of them would cover each other.
const MAX_TAGS: usize = 6;

pub fn build(out: &mut Overlay, ed: &mut Editor, session: &Session) {
    let theme = ed.theme();
    let Some(edit) = &mut ed.mesh_edit else { return };
    let world = edit.world(session.doc());
    let color = line_color(theme.accent, 1.0);
    let line =
        |&(a, b): &(Vec3, Vec3)| Line { a: world.transform_point3(a), b: world.transform_point3(b), color, width: 3.4 };
    out.lines_on_top.extend(edit.cut_lines(session).iter().map(line));
}

/// Moves the cut to the clicked place of the model.
pub fn click(view: &View, pos: Pos2, ed: &mut Editor, session: &Session) {
    let Some(instance) = ed.cage(session) else { return };
    let Some(hit) = pick_instance(&view.ray(pos), &instance) else { return };
    let Some(cut) = ed.mesh_edit.as_mut().and_then(|e| e.cut.as_mut()) else { return };
    let place = instance.world.inverse().transform_point3(hit.point);
    cut.move_to(place, Extent::new(&instance.mesh.mesh, instance.world, cut.axis));
}

/// Ruler along the model with the length of every piece.
pub fn paint(painter: &Painter, view: &View, ed: &mut Editor, session: &Session, theme: &Theme) {
    let Some(instance) = ed.cage(session) else { return };
    let Some(cut) = ed.mesh_edit.as_ref().and_then(|e| e.cut.as_ref()) else { return };
    let axis = cut.axis as usize;
    let extent = Extent::new(&instance.mesh.mesh, instance.world, cut.axis);
    let mut places = cut.places(extent);
    places.extend([extent.min, extent.max]);
    places.sort_by(f32::total_cmp);
    let Some(corner) = side(view, &instance, axis) else { return };
    let at = |place: f32| {
        let mut p = corner;
        p[axis] = place;
        view.project(instance.world.transform_point3(p))
    };
    let shift = vec2(16.0, 0.0);
    for (i, pair) in places.windows(2).enumerate() {
        let (Some(a), Some(b)) = (at(pair[0]), at(pair[1])) else { continue };
        let (a, b) = (a + shift, b + shift);
        painter.line_segment([a, b], Stroke::new(2.0, theme.accent));
        for end in [a, b] {
            painter.line_segment([end - vec2(5.0, 0.0), end + vec2(5.0, 0.0)], Stroke::new(2.0, theme.accent));
        }
        if i < MAX_TAGS {
            let meters = ((pair[1] - pair[0]) * extent.scale * 1000.0).round() / 1000.0;
            tag(painter, a + (b - a) * 0.5 + vec2(38.0, 0.0), &format!("{meters} m"), theme);
        }
    }
}

/// Corner of the edge of the box that is farthest to the right, where nothing is behind the ruler.
fn side(view: &View, instance: &Instance, axis: usize) -> Option<Vec3> {
    let corners = instance.mesh.mesh.bounds().corners();
    let middle = instance.mesh.mesh.bounds().center();
    let right = |corner: &Vec3| {
        let mut p = *corner;
        p[axis] = middle[axis];
        view.project(instance.world.transform_point3(p)).map(|s| s.x)
    };
    let found = corners.iter().filter_map(|c| Some((right(c)?, *c)));
    found.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, corner)| corner)
}
