use super::View;
use super::drag::{Drag, begin, gizmo, snap, steps};
use super::gizmo::Handle;
use super::grip::{self, AmountArrow};
use super::moving::Pointed;
use super::painting;
use super::rigging::RigInput;
use super::sculpting;
use super::selecting::{click, click_target, hit, select_box};
use super::snap::{Snap, Target};
use super::typing::Typing;
use super::{context_menu, fly, knife, lining, measured_cut, measuring, opening, scattering};
use crate::editor::{Editor, Tool};
use crate::settings::SnapTo;
use crate::theme::Theme;
use eframe::egui::{CursorIcon, Event, Modifiers, Painter, PointerButton, Pos2, Rect, Response, Ui};
use glam::Vec3;
use polyonga_core::{ObjectId, Session};

#[derive(Default)]
pub struct ViewInput {
    /// Number of the project that is worked on.
    project: u64,
    pub(super) drag: Option<Drag>,
    pub(super) pointed: Pointed,
    /// The drag ended with a key while the button is still down.
    pub(super) is_spent: bool,
    rig: RigInput,
    hovered_handle: Option<Handle>,
    is_on_arrow: bool,
    pub hovered: Option<ObjectId>,
    pointer: Option<Pos2>,
    /// The right button was used to fly, so letting it go is no click.
    has_flown: bool,
    /// The right button was clicked in this frame.
    pub asks_menu: bool,
    pub(super) snap: Option<Snap>,
    /// Places that can be measured, for one state of the scene.
    measurable: Option<(u64, Snap)>,
    /// What the pointer snaps to right now.
    pub(super) target: Option<Target>,
}

impl ViewInput {
    pub fn update(&mut self, ui: &Ui, response: &Response, rect: Rect, ed: &mut Editor, session: &mut Session) {
        if self.project != session.project() {
            // What is held belongs to a project that is gone.
            self.project = session.project();
            self.rig.end(session);
            (self.drag, self.snap, self.target, self.measurable) = (None, None, None, None);
        }
        let typing = std::mem::take(&mut ed.typing);
        let uses_wheel = self.turn_arrow(ui, response, ed, session);
        if uses_wheel {
            self.pointed.current = session.revision();
        }
        if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            // A field would get the numbers that are typed for what is dragged.
            ui.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
        }
        self.navigate(ui, response, rect, ed, session, !uses_wheel);
        let view = View { rect, camera: ed.camera };
        let modifiers = ui.input(|i| i.modifiers);
        let pos = response.hover_pos().or_else(|| response.interact_pointer_pos());
        self.pointer = pos;
        self.hovered = None;
        self.target = None;
        self.asks_menu = response.secondary_clicked() && !self.has_flown && !ed.is_placing();
        if let Some(pos) = pos.filter(|_| self.asks_menu) {
            context_menu::aim(&view, pos, ed, session);
        }
        if let Some(mut sculpt) = ed.sculpt.take() {
            (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
            let result = sculpting::update(ui, response, &view, pos, &mut sculpt, session, &mut ed.evaluator);
            ed.sculpt = Some(sculpt);
            ed.report(result);
            return;
        }
        if let Some(mut painting) = ed.painting.take() {
            (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
            let before = painting.color;
            let result = painting::update(ui, response, &view, pos, &mut painting, session);
            if painting.color != before {
                // A picked color of the palette is marked there.
                let swatches = &session.doc().palette.swatches;
                let same = swatches.iter().position(|s| s.color == painting.color);
                ed.swatch = same.map_or(ed.swatch, |i| i as u16);
            }
            if painting.stroke.is_some() && painting.tool.has_color() {
                ed.note_used(painting.color);
            }
            ed.painting = Some(painting);
            ed.report(result);
            return;
        }
        if ed.workspace.has_bones() && ed.rig_target(session).is_some() {
            (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
            self.rig.update(ui, response, &view, pos, ed, session);
            return;
        }
        self.rig.end(session);
        if ed.hole.is_some() {
            (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
            opening::update(ui, response, &view, pos, ed, session);
            return;
        }
        if ed.scatter.is_some() {
            (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
            scattering::update(ui, response, &view, pos, ed, session);
            return;
        }
        if ed.along.is_some() {
            (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
            lining::update(ui, response, &view, pos, ed, session);
            return;
        }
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
            let arrow = AmountArrow::new(ed, session, &view);
            self.is_on_arrow = arrow.is_some_and(|a| a.is_hit(&view, pos));
            self.hovered_handle = gizmo.filter(|_| !self.is_on_arrow).and_then(|g| g.hit(&view, pos));
        }
        let is_down = ui.input(|i| i.pointer.primary_down());
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.is_spent = false;
        }
        let is_held = response.is_pointer_button_down_on() && is_down && !self.is_spent;
        ed.typing = typing;
        // A number does not have to wait until the pointer moves.
        let is_typed = is_held && self.drag.is_none() && !ed.typing.is_empty();
        // With a number, the drag has begun before the pointer went far enough for one.
        let can_start = self.drag.is_none() && !self.is_spent;
        if can_start && (response.drag_started_by(PointerButton::Primary) || is_typed) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            let drag = begin(&view, origin, gizmo, ed, session, modifiers);
            self.begin_drag(drag, session);
            self.snap = self.drag.as_ref().and_then(|drag| snap(drag, &view, origin, ed, session));
        }
        self.continue_drag(&view, pos, modifiers, ed, session);
        let is_measuring = ed.mesh_edit.as_ref().is_some_and(|e| e.cut.is_some());
        if is_measuring && !modifiers.alt && response.dragged_by(PointerButton::Primary) {
            measured_cut::click(&view, pos, ed, session);
        }
        if ed.typing.is_given_up {
            self.give_up(ed, session);
        }
        let is_ended = ed.typing.is_done || ed.typing.is_given_up;
        self.is_spent |= is_ended;
        if response.drag_stopped_by(PointerButton::Primary) || (self.drag.is_some() && !is_down) || is_ended {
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
        let is_on_handle = self.hovered_handle.is_some() || self.is_on_arrow;
        if is_held && !self.is_spent && (self.is_moving() || (self.drag.is_none() && is_on_handle)) {
            ed.typing.is_open = true;
        } else {
            ed.typing = Typing::default();
        }
        if self.drag.is_none() && self.hovered_handle.is_none() && ed.mesh_edit.is_none() {
            self.hovered = hit(&view, pos, ed, session)
                .map(|h| if ed.tool == Tool::Canvas { h.id } else { click_target(h.id, ed, session) });
        }
        // Two quick clicks right after another one count as three.
        let is_double = response.double_clicked() || response.triple_clicked();
        let works_on_faces = matches!(ed.tool, Tool::Paint | Tool::Pick | Tool::Canvas);
        if is_double && ed.mesh_edit.is_none() && !works_on_faces {
            // Reaches into groups.
            if let Some(hit) = hit(&view, pos, ed, session) {
                session.select(hit.id, false);
            }
        } else if response.clicked() && !is_on_handle && !self.is_spent {
            click(&view, pos, modifiers, ed, session);
        }
        if is_on_handle || self.is_moving() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if works_on_faces {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    /// The wheel changes the number of rounds while the pointer is on the arrow.
    fn turn_arrow(&self, ui: &Ui, response: &Response, ed: &mut Editor, session: &mut Session) -> bool {
        let adjust = ed.mesh_edit.as_mut().and_then(|e| e.adjust.as_mut());
        if !self.is_on_arrow || !response.contains_pointer() || adjust.is_none_or(|a| a.rounds().is_none()) {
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

    /// Right button orbits, middle button or shift pans, wheel zooms, keys fly.
    fn navigate(
        &mut self,
        ui: &Ui,
        response: &Response,
        rect: Rect,
        ed: &mut Editor,
        session: &Session,
        can_zoom: bool,
    ) {
        if ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary)) {
            self.has_flown = false;
        }
        let is_flying = fly::update(ui, response, ed, session);
        self.has_flown |= is_flying;
        let delta = response.drag_delta();
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let secondary = response.dragged_by(PointerButton::Secondary);
        let orbit = secondary || (alt && ed.painting.is_none() && response.dragged_by(PointerButton::Primary));
        if is_flying {
            ed.camera.look_around(glam::Vec2::new(delta.x, delta.y) * 0.004);
        } else if response.dragged_by(PointerButton::Middle) || (secondary && shift) {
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

    /// Clicks add places to the measurement. Points and edges attract the pointer.
    fn measure(&mut self, ui: &Ui, r: &Response, view: &View, pos: Pos2, ed: &mut Editor, session: &Session) {
        (self.drag, self.hovered_handle, self.is_on_arrow) = (None, None, false);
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
        self.pointer.filter(|_| self.drag.is_none() && self.hovered_handle.is_none() && !self.is_on_arrow)
    }

    pub fn paint(&self, painter: &Painter, view: &View, ed: &mut Editor, session: &Session, theme: &Theme) {
        if let (Some(Drag::Box { from }), Some(pos)) = (&self.drag, self.pointer) {
            painter.rect_filled(Rect::from_two_pos(*from, pos), 2.0, theme.accent.gamma_multiply(0.22));
        }
        if ed.is_placing() {
            opening::paint(painter, view, ed, theme);
            scattering::paint(painter, view, ed, theme);
            lining::paint(painter, view, ed, theme);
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
        measured_cut::paint(painter, view, ed, session, theme);
        let gizmo = gizmo(ed, session);
        if let Some(gizmo) = gizmo {
            let active = match &self.drag {
                Some(Drag::Handle { handle, .. }) => Some(*handle),
                _ => self.hovered_handle,
            };
            gizmo.paint(painter, view, active, theme);
            self.paint_amount(painter, view, &gizmo, theme);
        }
        let is_moving = matches!(self.drag, Some(Drag::Handle { .. } | Drag::Box { .. }));
        if let Some(arrow) = AmountArrow::new(ed, session, view).filter(|_| !is_moving) {
            let is_active = self.is_on_arrow || matches!(self.drag, Some(Drag::Grip { .. }));
            let adjust = ed.mesh_edit.as_mut().and_then(|e| e.adjust.as_mut());
            let rounds = adjust.and_then(|a| a.rounds().map(|r| *r.0));
            arrow.paint(painter, view, is_active, theme, ed.i18n(), rounds);
        }
    }
}
