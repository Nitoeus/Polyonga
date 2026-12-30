use super::View;
use super::drag::{Drag, apply, begin, change, gizmo, is_snapping, snap, steps};
use super::gizmo::Handle;
use super::grip::{self, Ball};
use super::knife;
use super::measuring;
use super::paint::paint;
use super::painting;
use super::rigging::RigInput;
use super::sculpting;
use super::selecting::{click, click_target, hit, select_box};
use super::snap::{Snap, Target};
use crate::editor::{Editor, Tool};
use crate::settings::SnapTo;
use crate::theme::Theme;
use eframe::egui::{CursorIcon, Event, Modifiers, Painter, PointerButton, Pos2, Rect, Response, Ui};
use glam::Vec3;
use polyonga_core::{ObjectId, Session};

#[derive(Default)]
pub struct ViewInput {
    drag: Option<Drag>,
    rig: RigInput,
    hovered_handle: Option<Handle>,
    is_on_ball: bool,
    pub hovered: Option<ObjectId>,
    pointer: Option<Pos2>,
    snap: Option<Snap>,
    /// Places that can be measured, for one state of the scene.
    measurable: Option<(u64, Snap)>,
    /// What the pointer snaps to right now.
    target: Option<Target>,
}

impl ViewInput {
    pub fn update(&mut self, ui: &Ui, response: &Response, rect: Rect, ed: &mut Editor, session: &mut Session) {
        let uses_wheel = self.turn_ball(ui, response, ed, session);
        self.navigate(ui, response, rect, ed, !uses_wheel);
        let view = View { rect, camera: ed.camera };
        let modifiers = ui.input(|i| i.modifiers);
        let pos = response.hover_pos().or_else(|| response.interact_pointer_pos());
        self.pointer = pos;
        self.hovered = None;
        self.target = None;
        if let Some(mut sculpt) = ed.sculpt.take() {
            (self.drag, self.hovered_handle, self.is_on_ball) = (None, None, false);
            let result = sculpting::update(ui, response, &view, pos, &mut sculpt, session, &mut ed.evaluator);
            ed.sculpt = Some(sculpt);
            ed.report(result);
            return;
        }
        if let Some(mut painting) = ed.painting.take() {
            (self.drag, self.hovered_handle, self.is_on_ball) = (None, None, false);
            let before = painting.color;
            let result = painting::update(ui, response, &view, pos, &mut painting, session);
            if painting.color != before {
                // A picked color of the palette is marked there.
                let swatches = &session.doc().palette.swatches;
                let same = swatches.iter().position(|s| s.color == painting.color);
                ed.swatch = same.map_or(ed.swatch, |i| i as u16);
            }
            ed.painting = Some(painting);
            ed.report(result);
            return;
        }
        if ed.workspace.has_bones() && ed.rig_target(session).is_some() {
            (self.drag, self.hovered_handle, self.is_on_ball) = (None, None, false);
            self.rig.update(ui, response, &view, pos, ed, session);
            return;
        }
        self.rig.end(session);
        let Some(pos) = pos else {
            if !response.dragged() {
                self.drag = None;
            }
            return;
        };
        if ed.placing.is_some() {
            self.place(response, &view, pos, modifiers, ed, session);
            return;
        }
        if ed.tool == Tool::Measure {
            self.measure(ui, response, &view, pos, ed, session);
            return;
        }
        let gizmo = if self.drag.is_none() { gizmo(ed, session) } else { None };
        if self.drag.is_none() {
            let ball = Ball::new(ed, session, &view, gizmo.is_some());
            self.is_on_ball = ball.is_some_and(|b| b.is_hit(&view, pos));
            self.hovered_handle = gizmo.filter(|_| !self.is_on_ball).and_then(|g| g.hit(&view, pos));
        }
        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            self.drag = begin(&view, origin, gizmo, ed, session, modifiers);
            self.snap = self.drag.as_ref().and_then(|drag| snap(drag, &view, origin, ed, session));
        }
        self.continue_drag(&view, pos, modifiers, ed, session);
        if response.drag_stopped_by(PointerButton::Primary)
            || (self.drag.is_some() && !ui.input(|i| i.pointer.primary_down()))
        {
            if let Some(Drag::Box { from }) = self.drag.take() {
                select_box(&view, Rect::from_two_pos(from, pos), modifiers.shift, ed, session);
            }
            self.drag = None;
            self.snap = None;
            if let Some(edit) = &mut ed.mesh_edit {
                edit.forget_weights();
            }
            session.set_gesture(false);
        }
        if self.drag.is_none() && self.hovered_handle.is_none() && ed.mesh_edit.is_none() {
            self.hovered = hit(&view, pos, ed, session).map(|h| click_target(h.id, session));
        }
        // Two quick clicks right after another one count as three.
        let is_double = response.double_clicked() || response.triple_clicked();
        if is_double && ed.mesh_edit.is_none() && !matches!(ed.tool, Tool::Paint | Tool::Pick) {
            // Reaches into groups.
            if let Some(hit) = hit(&view, pos, ed, session) {
                session.select(hit.id, false);
            }
        } else if response.clicked() && self.hovered_handle.is_none() && !self.is_on_ball {
            click(&view, pos, modifiers, ed, session);
        }
        let is_moving = matches!(self.drag, Some(Drag::Handle { .. } | Drag::Body { .. } | Drag::Grip { .. }));
        if self.hovered_handle.is_some() || self.is_on_ball || is_moving {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if matches!(ed.tool, Tool::Paint | Tool::Pick) {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    /// The wheel changes the number of rounds while the pointer is on the ball.
    fn turn_ball(&self, ui: &Ui, response: &Response, ed: &mut Editor, session: &mut Session) -> bool {
        let adjust = ed.mesh_edit.as_mut().and_then(|e| e.adjust.as_mut());
        if !self.is_on_ball || !response.contains_pointer() || adjust.is_none_or(|a| a.rounds().is_none()) {
            return false;
        }
        let turns: i32 = ui.input(|i| {
            let turn = |e: &Event| match e {
                Event::MouseWheel { delta, .. } if delta.y != 0.0 => delta.y.signum() as i32,
                _ => 0,
            };
            i.events.iter().map(turn).sum()
        });
        if turns != 0 {
            grip::change(ed, session, None, turns);
        }
        true
    }

    /// Right button orbits, middle button or shift pans, wheel zooms.
    fn navigate(&mut self, ui: &Ui, response: &Response, rect: Rect, ed: &mut Editor, can_zoom: bool) {
        let delta = response.drag_delta();
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let secondary = response.dragged_by(PointerButton::Secondary);
        let orbit = secondary || (alt && ed.painting.is_none() && response.dragged_by(PointerButton::Primary));
        if response.dragged_by(PointerButton::Middle) || (secondary && shift) {
            ed.camera.pan(glam::Vec2::new(delta.x, delta.y) / rect.height());
        } else if orbit {
            ed.camera.orbit(glam::Vec2::new(delta.x, delta.y) * 0.008);
        }
        if can_zoom && response.contains_pointer() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            if scroll != 0.0 || zoom != 1.0 {
                ed.camera.zoom((-scroll * 0.0022).exp() / zoom);
            }
        }
    }

    fn place(&mut self, r: &Response, view: &View, pos: Pos2, keys: Modifiers, ed: &mut Editor, session: &mut Session) {
        let ray = view.ray(pos);
        let hit = hit(view, pos, ed, session);
        let grid = steps(ed, keys).length;
        let lang = ed.settings.lang;
        let Some(placing) = &mut ed.placing else { return };
        placing.move_to(hit, ray.hit_plane(Vec3::ZERO, Vec3::Y), grid);
        if r.clicked() {
            let placed = placing.commit(session, lang);
            // Shift keeps placing copies.
            if ed.report(placed).is_some() && !keys.shift {
                ed.placing = None;
            }
        }
    }

    fn continue_drag(&mut self, view: &View, pos: Pos2, keys: Modifiers, ed: &mut Editor, session: &mut Session) {
        match &self.drag {
            Some(Drag::Handle { .. } | Drag::Body { .. }) => self.move_things(view, pos, keys, ed, session),
            Some(Drag::Grip { ball, from }) => {
                if let Some(amount) = ball.drag(view, *from, pos)
                    && !grip::change(ed, session, Some(amount), 0)
                {
                    self.drag = None;
                }
            }
            Some(Drag::Paint) => {
                session.set_gesture(true);
                paint(view, pos, false, ed, session);
            }
            Some(Drag::Box { .. }) | None => {}
        }
    }

    fn move_things(&mut self, view: &View, pos: Pos2, keys: Modifiers, ed: &mut Editor, session: &mut Session) {
        let Some(drag @ (Drag::Handle { start, .. } | Drag::Body { start, .. })) = &self.drag else { return };
        let to = ed.settings.snap_to;
        let target = self.snap.as_mut().filter(|_| is_snapping(ed, keys)).and_then(|s| s.find(view, pos, to));
        let found = self.snap.as_ref().zip(target);
        let Some((change, is_on_target)) = change(drag, view, pos, steps(ed, keys), found) else { return };
        self.target = target.filter(|_| is_on_target);
        session.set_gesture(true);
        let result = apply(change, start, ed, session);
        ed.report(result);
    }

    /// Clicks add places to the measurement. Points and edges attract the pointer.
    fn measure(&mut self, ui: &Ui, r: &Response, view: &View, pos: Pos2, ed: &mut Editor, session: &Session) {
        (self.drag, self.hovered_handle, self.is_on_ball) = (None, None, false);
        let shown = ed.scene_count(session);
        if self.measurable.as_ref().is_none_or(|(known, _)| *known != shown) {
            self.measurable = Some((shown, Snap::scene(ed, session)));
        }
        let everything = SnapTo { grid: false, points: true, edges: true, faces: true };
        self.target = self.measurable.as_mut().and_then(|(_, snap)| snap.find(view, pos, everything));
        if let Some(target) = self.target.filter(|_| r.clicked()) {
            measuring::add(&mut ed.measured, target.point);
        }
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }

    /// Pointer position while nothing is dragged and no handle is below it.
    pub fn free_pointer(&self) -> Option<Pos2> {
        self.pointer.filter(|_| self.drag.is_none() && self.hovered_handle.is_none() && !self.is_on_ball)
    }

    pub fn paint(&self, painter: &Painter, view: &View, ed: &mut Editor, session: &Session, theme: &Theme) {
        if let (Some(Drag::Box { from }), Some(pos)) = (&self.drag, self.pointer) {
            painter.rect_filled(Rect::from_two_pos(*from, pos), 2.0, theme.accent.gamma_multiply(0.22));
        }
        if ed.placing.is_some() {
            return;
        }
        if ed.workspace.has_bones() {
            self.rig.paint(painter, view, ed, session);
            return;
        }
        measuring::paint(painter, view, &ed.measured, self.target.map(|t| t.point), theme);
        if let Some(target) = &self.target {
            target.paint(painter, view, theme, ed.i18n());
        }
        knife::paint(painter, view, self.pointer, ed, session, theme);
        let gizmo = gizmo(ed, session);
        if let Some(gizmo) = gizmo {
            let active = match &self.drag {
                Some(Drag::Handle { handle, .. }) => Some(*handle),
                _ => self.hovered_handle,
            };
            gizmo.paint(painter, view, active, theme);
        }
        let is_moving = matches!(self.drag, Some(Drag::Handle { .. } | Drag::Box { .. }));
        if let Some(ball) = Ball::new(ed, session, view, gizmo.is_some()).filter(|_| !is_moving) {
            let is_active = self.is_on_ball || matches!(self.drag, Some(Drag::Grip { .. }));
            let adjust = ed.mesh_edit.as_mut().and_then(|e| e.adjust.as_mut());
            let rounds = adjust.and_then(|a| a.rounds().map(|r| *r.0));
            ball.paint(painter, view, is_active, theme, ed.i18n(), rounds);
        }
    }
}
