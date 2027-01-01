//! Shows where copies would stand, and puts them there with a click.

use super::View;
use crate::editor::Editor;
use crate::theme::Theme;
use eframe::egui::{CursorIcon, Painter, Pos2, Response, Stroke, Ui};
use polyonga_core::Session;
use polyonga_render::pick::pick;

pub fn update(ui: &Ui, response: &Response, view: &View, pos: Option<Pos2>, ed: &mut Editor, session: &mut Session) {
    let Some(mut tool) = ed.scatter.take() else { return };
    let mut result = Ok(());
    // The copies would be in the way of the places for others.
    if let Some(pos) = pos.filter(|_| !tool.has_copies() || response.clicked()) {
        let own = tool.is_own(session.doc());
        let count = ed.scene_count(session);
        let scene = ed.scene(session);
        let hit = pick(&view.ray(pos), scene.iter().filter(|i| !i.is_operand && !own.contains(&i.id)));
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        if !response.clicked() || hit.is_some() {
            tool.aim(hit, count, scene);
        }
        if response.clicked() && hit.is_some() {
            let i18n = ed.i18n();
            result = tool.make(ed, session, i18n);
        }
    }
    ed.scatter = Some(tool);
    ed.report(result);
}

pub fn paint(painter: &Painter, view: &View, ed: &Editor, theme: &Theme) {
    let Some(tool) = &ed.scatter else { return };
    for pos in tool.places.iter().filter_map(|&place| view.project(place)) {
        painter.circle(pos, 4.0, theme.accent, Stroke::new(1.0, theme.on_accent));
    }
}
