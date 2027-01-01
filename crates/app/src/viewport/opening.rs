//! The hole tool in the 3D view: a preview on the wall with the distances to its edges.

use super::View;
use super::drag::fine_steps;
use super::measuring::tag;
use super::selecting::hit;
use crate::editor::Editor;
use crate::theme::Theme;
use eframe::egui::{CursorIcon, Painter, Pos2, Response, Shape, Stroke, Ui};
use glam::Vec2;
use polyonga_core::{Session, Spot};

/// Shortest line on the screen that has room for its number.
const ROOM: f32 = 34.0;

pub fn update(ui: &Ui, response: &Response, view: &View, pos: Option<Pos2>, ed: &mut Editor, session: &mut Session) {
    let Some(mut tool) = ed.hole.take() else { return };
    let keys = ui.input(|i| i.modifiers);
    if let Some(pos) = pos {
        let hit = hit(view, pos, ed, session);
        let step = hit.as_ref().and_then(|h| fine_steps(ed, keys, view, h.point).length);
        tool.aim(hit, step);
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    tool.refresh(ed.scene(session));
    if pos.is_none() || !response.clicked() || tool.spot.is_none() {
        ed.hole = Some(tool);
        return;
    }
    let result = tool.commit(session, ed.i18n());
    let cut = ed.report(result);
    if let Some(id) = cut {
        ed.tell_failed_hole(session, id);
    }
    // Shift keeps cutting; so does a hole that did not fit, because its size has to change.
    if cut.is_none() || keys.shift {
        ed.hole = Some(tool);
    }
}

pub fn paint(painter: &Painter, view: &View, ed: &Editor, theme: &Theme) {
    let Some(spot) = ed.hole.as_ref().and_then(|t| t.spot.as_ref()) else { return };
    let color = if spot.fits { theme.accent } else { theme.danger };
    let outline: Option<Vec<Pos2>> = spot.outline().into_iter().map(|p| view.project(p)).collect();
    let Some(outline) = outline else { return };
    painter.add(Shape::convex_polygon(outline, color.gamma_multiply(0.4), Stroke::new(2.0, color)));
    if spot.fits {
        rulers(painter, view, spot, theme);
    }
    if let Some(center) = view.project(spot.wall.at(spot.center, spot.wall.level)) {
        let size = spot.hole.size();
        tag(painter, center, &format!("{} × {}", meters(size.x), meters(size.y)), theme);
    }
}

/// Lines to the edges of the wall with their lengths.
fn rulers(painter: &Painter, view: &View, spot: &Spot, theme: &Theme) {
    let (wall, center, half) = (&spot.wall, spot.center, spot.hole.size() * 0.5);
    let ends = [
        (Vec2::new(center.x - half.x, center.y), Vec2::new(wall.min.x, center.y)),
        (Vec2::new(center.x + half.x, center.y), Vec2::new(wall.max.x, center.y)),
        (Vec2::new(center.x, center.y - half.y), Vec2::new(center.x, wall.min.y)),
        (Vec2::new(center.x, center.y + half.y), Vec2::new(center.x, wall.max.y)),
    ];
    for ((from, to), gap) in ends.into_iter().zip(spot.gaps()) {
        let [a, b] = [from, to].map(|p| view.project(wall.at(p, wall.level)));
        let (Some(a), Some(b)) = (a, b) else { continue };
        if gap < 1e-3 {
            continue;
        }
        painter.line_segment([a, b], Stroke::new(1.5, theme.accent));
        painter.circle_filled(b, 3.0, theme.accent);
        if a.distance(b) > ROOM {
            tag(painter, a + (b - a) * 0.5, &meters(gap), theme);
        }
    }
}

fn meters(length: f32) -> String {
    format!("{} m", (length * 1000.0).round() / 1000.0)
}
