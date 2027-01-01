//! Shows the line that copies are put along. Clicks add places to it, and dragging moves them.

use super::View;
use super::drag::steps;
use crate::along::{AlongTool, Spot};
use crate::editor::Editor;
use crate::theme::Theme;
use eframe::egui::{CursorIcon, Painter, PointerButton, Pos2, Response, Stroke, Ui};
use glam::Vec3;
use polyonga_core::Session;
use polyonga_render::pick::pick;

/// Places on the ground close to the horizon would make a line without an end.
const FARTHEST: f32 = 1000.0;
/// Distance to the pointer at which something can be taken.
const REACH: f32 = 10.0;

pub fn update(ui: &Ui, response: &Response, view: &View, pos: Option<Pos2>, ed: &mut Editor, session: &mut Session) {
    let Some(mut tool) = ed.along.take() else { return };
    let keys = ui.input(|i| i.modifiers);
    let i18n = ed.i18n();
    let mut result = Ok(());
    tool.pointed = None;
    if !tool.is_held() {
        tool.hovered = None;
    }
    if let Some(pos) = pos {
        let own = tool.is_own(session.doc());
        let ray = view.ray(pos);
        let hit = pick(&ray, ed.scene(session).iter().filter(|i| !i.is_operand && !own.contains(&i.id)));
        let ground = ray.hit_plane(Vec3::ZERO, Vec3::Y).filter(|p| p.distance(view.camera.eye()) < FARTHEST);
        tool.aim(hit, ground, steps(ed, keys).length);
        if !tool.is_held() && !keys.alt {
            tool.hovered = spot(&tool, view, pos);
            if response.drag_started_by(PointerButton::Primary) {
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                if let Some(spot) = spot(&tool, view, origin) {
                    tool.grab(spot);
                }
            }
        }
        if tool.is_held() {
            result = tool.drag(session, i18n);
        } else if response.clicked() {
            result = match tool.hovered {
                Some(spot @ Spot::Between(_)) => tool.split(spot, session, i18n),
                // On another place, such as the first one of a fence that goes all around.
                Some(Spot::Place(i)) if tool.adds => {
                    tool.pointed = Some(tool.points[i]);
                    tool.click(session, i18n)
                }
                Some(Spot::Place(_)) => Ok(()),
                None => tool.click(session, i18n),
            };
        }
        let icon = match tool.hovered {
            _ if tool.is_held() => CursorIcon::Grabbing,
            Some(_) => CursorIcon::Grab,
            None if tool.adds => CursorIcon::Crosshair,
            None => CursorIcon::Default,
        };
        ui.ctx().set_cursor_icon(icon);
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        tool.release();
    }
    ed.along = Some(tool);
    ed.report(result);
}

/// What a click at a position would take. Places come before the middles between them.
fn spot(tool: &AlongTool, view: &View, pos: Pos2) -> Option<Spot> {
    let nearest = |points: &[Vec3]| {
        let on_screen = points.iter().enumerate().filter_map(|(i, &p)| Some((i, view.project(p)?.distance(pos))));
        on_screen.filter(|(_, way)| *way < REACH).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    };
    nearest(&tool.points).map(Spot::Place).or_else(|| nearest(&tool.middles()).map(Spot::Between))
}

pub fn paint(painter: &Painter, view: &View, ed: &Editor, theme: &Theme) {
    let Some(tool) = &ed.along else { return };
    line(painter, view, tool, theme);
    let size = |spot: Spot, size: f32| if tool.hovered == Some(spot) { size + 2.0 } else { size };
    for (i, pos) in tool.middles().into_iter().enumerate().filter_map(|(i, p)| Some((i, view.project(p)?))) {
        let radius = size(Spot::Between(i), 4.0);
        painter.circle(pos, radius, theme.on_accent, Stroke::new(1.5, theme.accent));
    }
    for (i, pos) in tool.points.iter().enumerate().filter_map(|(i, &p)| Some((i, view.project(p)?))) {
        let fill = if i == 0 { theme.selected } else { theme.accent };
        painter.circle(pos, size(Spot::Place(i), 6.0), fill, Stroke::new(1.5, theme.on_accent));
    }
    if let Some(pos) = tool.next().filter(|_| tool.hovered.is_none()).and_then(|p| view.project(p)) {
        painter.circle_stroke(pos, 6.0, Stroke::new(2.0, theme.accent));
    }
}

/// The line, and where the copies up to the pointer would stand.
fn line(painter: &Painter, view: &View, tool: &AlongTool, theme: &Theme) {
    let (line, places) = tool.preview();
    let points: Vec<Option<Pos2>> = line.iter().map(|&p| view.project(p)).collect();
    for pair in points.windows(2) {
        // Parts behind the camera have no place on the screen.
        if let [Some(a), Some(b)] = pair {
            painter.line_segment([*a, *b], Stroke::new(2.0, theme.accent));
        }
    }
    if tool.next().is_some() {
        for pos in places.into_iter().filter_map(|p| view.project(p)) {
            painter.circle(pos, 3.0, theme.on_accent, Stroke::new(1.0, theme.accent));
        }
    }
}
