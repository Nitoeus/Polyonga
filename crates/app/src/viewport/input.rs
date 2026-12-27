use super::View;
use super::gizmo::{Gizmo, Handle, Steps};
use super::paint::paint;
use super::selecting::{click, click_target, hit, select_box};
use crate::editor::{Editor, Tool};
use crate::mesh_edit::transform_verts;
use crate::theme::Theme;
use eframe::egui::{CursorIcon, Modifiers, Painter, PointerButton, Pos2, Rect, Response, Ui};
use glam::{Mat4, Quat, Vec3};
use polyonga_core::geometry::{Mesh, Shape};
use polyonga_core::{ObjectId, Session};

/// What the left mouse button is currently dragging.
enum Drag {
    Handle {
        gizmo: Gizmo,
        handle: Handle,
        from: Vec3,
        start: Start,
    },
    /// The object itself, sliding over the ground.
    Body {
        from: Vec3,
        start: Start,
    },
    Box {
        from: Pos2,
    },
    Paint,
}

/// State before the drag. Every frame starts from here, so rounding cannot add up.
enum Start {
    Objects(Vec<(ObjectId, Mat4)>),
    Verts { mesh: Mesh, verts: Vec<u32>, world: Mat4 },
}

#[derive(Default)]
pub struct ViewInput {
    drag: Option<Drag>,
    hovered_handle: Option<Handle>,
    pub hovered: Option<ObjectId>,
    pointer: Option<Pos2>,
}

impl ViewInput {
    pub fn update(&mut self, ui: &Ui, response: &Response, rect: Rect, ed: &mut Editor, session: &mut Session) {
        self.navigate(ui, response, rect, ed);
        let view = View { rect, camera: ed.camera };
        let modifiers = ui.input(|i| i.modifiers);
        let pos = response.hover_pos().or_else(|| response.interact_pointer_pos());
        self.pointer = pos;
        self.hovered = None;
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
        let gizmo = if self.drag.is_none() { gizmo(ed, session) } else { None };
        if self.drag.is_none() {
            self.hovered_handle = gizmo.and_then(|g| g.hit(&view, pos));
        }
        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            self.drag = begin(&view, origin, gizmo, ed, session, modifiers);
        }
        self.continue_drag(&view, pos, modifiers, ed, session);
        if response.drag_stopped_by(PointerButton::Primary)
            || (self.drag.is_some() && !ui.input(|i| i.pointer.primary_down()))
        {
            if let Some(Drag::Box { from }) = self.drag.take() {
                select_box(&view, Rect::from_two_pos(from, pos), modifiers.shift, ed, session);
            }
            session.set_gesture(false);
        }
        if self.drag.is_none() && self.hovered_handle.is_none() && ed.mesh_edit.is_none() {
            self.hovered = hit(&view, pos, ed, session).map(|h| click_target(h.id, session));
        }
        if response.double_clicked() && ed.mesh_edit.is_none() && ed.tool != Tool::Paint {
            // Reaches into groups.
            if let Some(hit) = hit(&view, pos, ed, session) {
                session.select(hit.id, false);
            }
        } else if response.clicked() && self.hovered_handle.is_none() {
            click(&view, pos, modifiers, ed, session);
        }
        if self.hovered_handle.is_some() || matches!(self.drag, Some(Drag::Handle { .. } | Drag::Body { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if ed.tool == Tool::Paint {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    /// Right button orbits, middle button or shift pans, wheel zooms.
    fn navigate(&mut self, ui: &Ui, response: &Response, rect: Rect, ed: &mut Editor) {
        let delta = response.drag_delta();
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let secondary = response.dragged_by(PointerButton::Secondary);
        let orbit = secondary || (alt && response.dragged_by(PointerButton::Primary));
        if response.dragged_by(PointerButton::Middle) || (secondary && shift) {
            ed.camera.pan(glam::Vec2::new(delta.x, delta.y) / rect.height());
        } else if orbit {
            ed.camera.orbit(glam::Vec2::new(delta.x, delta.y) * 0.008);
        }
        if response.contains_pointer() {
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
        let steps = steps(ed, keys);
        let (change, start) = match &self.drag {
            Some(Drag::Handle { gizmo, handle, from, start }) => {
                let Some(to) = gizmo.grab(*handle, view, pos) else { return };
                (gizmo.change(*handle, view, *from, to, steps), start)
            }
            Some(Drag::Body { from, start }) => {
                let Some(to) = view.ray(pos).hit_plane(*from, Vec3::Y) else { return };
                let snap = |v: f32| steps.length.map_or(v, |s| (v / s).round() * s);
                let offset = to - *from;
                (Mat4::from_translation(Vec3::new(snap(offset.x), 0.0, snap(offset.z))), start)
            }
            Some(Drag::Paint) => {
                session.set_gesture(true);
                paint(view, pos, false, ed, session);
                return;
            }
            Some(Drag::Box { .. }) | None => return,
        };
        session.set_gesture(true);
        let result = apply(change, start, ed, session);
        ed.report(result);
    }

    /// Pointer position while nothing is dragged and no handle is below it.
    pub fn free_pointer(&self) -> Option<Pos2> {
        self.pointer.filter(|_| self.drag.is_none() && self.hovered_handle.is_none())
    }

    pub fn paint(&self, painter: &Painter, view: &View, ed: &mut Editor, session: &Session, theme: &Theme) {
        if let (Some(Drag::Box { from }), Some(pos)) = (&self.drag, self.pointer) {
            painter.rect_filled(Rect::from_two_pos(*from, pos), 2.0, theme.accent.gamma_multiply(0.22));
        }
        if ed.placing.is_some() {
            return;
        }
        if let Some(gizmo) = gizmo(ed, session) {
            let active = match &self.drag {
                Some(Drag::Handle { handle, .. }) => Some(*handle),
                _ => self.hovered_handle,
            };
            gizmo.paint(painter, view, active, theme);
        }
    }
}

/// Snap steps from the settings. Ctrl switches snapping off while it is held, or on.
fn steps(ed: &Editor, keys: Modifiers) -> Steps {
    if ed.settings.snap == keys.command {
        return Steps::default();
    }
    Steps { length: Some(ed.settings.grid), angle: Some(ed.settings.angle), factor: Some(0.1) }
}

fn gizmo(ed: &mut Editor, session: &Session) -> Option<Gizmo> {
    if !matches!(ed.tool, Tool::Move | Tool::Rotate | Tool::Scale) {
        return None;
    }
    let doc = session.doc();
    if let Some(edit) = &ed.mesh_edit {
        let (_, rotation, _) = doc.world_matrix(edit.id).to_scale_rotation_translation();
        return Some(Gizmo::new(ed.tool, edit.center(doc)?, rotation));
    }
    let ids = doc.top_level(&session.selection);
    let first = *ids.first()?;
    if ids.iter().any(|&id| doc.is_locked(id)) {
        return None;
    }
    let (_, rotation, position) = doc.world_matrix(first).to_scale_rotation_translation();
    let single = ids.len() == 1;
    let origin = if single && ed.tool != Tool::Rotate { position } else { ed.selection_bounds(session).center() };
    origin.is_finite().then(|| Gizmo::new(ed.tool, origin, if single { rotation } else { Quat::IDENTITY }))
}

fn begin(
    view: &View,
    pos: Pos2,
    gizmo: Option<Gizmo>,
    ed: &mut Editor,
    session: &mut Session,
    keys: Modifiers,
) -> Option<Drag> {
    if keys.alt {
        return None;
    }
    if let Some(gizmo) = gizmo
        && let Some(handle) = gizmo.hit(view, pos)
        && let Some(from) = gizmo.grab(handle, view, pos)
        && let Some(start) = start(ed, session)
    {
        return Some(Drag::Handle { gizmo, handle, from, start });
    }
    if ed.tool == Tool::Paint {
        return Some(Drag::Paint);
    }
    if ed.mesh_edit.is_none()
        && ed.tool == Tool::Move
        && !keys.shift
        && let Some(hit) = hit(view, pos, ed, session)
    {
        let target = click_target(hit.id, session);
        if !session.selection.contains(&target) {
            session.select(target, false);
        }
        return Some(Drag::Body { from: hit.point, start: start(ed, session)? });
    }
    Some(Drag::Box { from: pos })
}

fn start(ed: &Editor, session: &Session) -> Option<Start> {
    let doc = session.doc();
    if let Some(edit) = &ed.mesh_edit {
        let mesh = edit.mesh(doc)?.clone();
        return Some(Start::Verts { verts: edit.touched(&mesh), world: doc.world_matrix(edit.id), mesh });
    }
    let ids = doc.top_level(&session.selection);
    Some(Start::Objects(ids.into_iter().map(|id| (id, doc.world_matrix(id))).collect()))
}

fn apply(change: Mat4, start: &Start, ed: &Editor, session: &mut Session) -> Result<(), String> {
    match start {
        Start::Objects(objects) => {
            session.edit(|doc| objects.iter().try_for_each(|&(id, world)| doc.set_world_matrix(id, change * world)))
        }
        Start::Verts { mesh, verts, world } => {
            let Some(edit) = &ed.mesh_edit else { return Ok(()) };
            let mesh = transform_verts(mesh, verts, *world, change);
            session.edit(|doc| {
                doc.get_mut(edit.id)?.shape = Some(Shape::Mesh(mesh));
                Ok(())
            })
        }
    }
}
