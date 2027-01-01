//! What happens while something is dragged, and how a drag ends.

use super::View;
use super::drag::{Drag, apply, change, fine_steps, is_snapping, steps};
use super::gizmo::{Gizmo, Steps};
use super::grip;
use super::input::ViewInput;
use super::measuring::{moved, tag};
use super::paint::paint;
use super::reference;
use super::typing::{exact, signed};
use crate::editor::Editor;
use crate::theme::Theme;
use eframe::egui::{Modifiers, Painter, Pos2, vec2};
use glam::Mat4;
use polyonga_core::Session;

/// What the pointer did to the dragged thing, before a number is typed.
#[derive(Default)]
pub(super) struct Pointed {
    change: Mat4,
    /// The same without snapping, which tells the direction of short ways too.
    way: Mat4,
    /// The amount of an operation went to its negative side.
    is_backward: bool,
    /// Text for the typed number.
    label: Option<String>,
    /// State of the project before the drag.
    revision: u64,
    /// State after the last change of the drag.
    pub(super) current: u64,
}

impl ViewInput {
    pub(super) fn begin_drag(&mut self, drag: Option<Drag>, session: &mut Session) {
        // The press may have ended the typing in a field, which is a step of its own.
        session.set_gesture(false);
        session.set_gesture(true);
        let is_backward = matches!(&drag, Some(Drag::Grip { arrow, .. }) if arrow.value < 0.0);
        self.pointed =
            Pointed { is_backward, revision: session.revision(), current: session.revision(), ..Pointed::default() };
        self.drag = drag;
    }

    pub(super) fn is_moving(&self) -> bool {
        matches!(self.drag, Some(Drag::Handle { .. } | Drag::Body { .. } | Drag::Grip { .. }))
    }

    /// Ends a drag that cannot go on. The button does nothing more until it is pressed again.
    fn stop(&mut self) {
        self.drag = None;
        self.is_spent = true;
    }

    pub(super) fn continue_drag(
        &mut self,
        view: &View,
        pos: Pos2,
        keys: Modifiers,
        ed: &mut Editor,
        session: &mut Session,
    ) {
        self.pointed.label = None;
        if self.is_moving() && self.pointed.current != session.revision() {
            // Something else changed the model, and going on would undo that.
            self.stop();
            return;
        }
        match &self.drag {
            Some(Drag::Handle { .. } | Drag::Body { .. }) if ed.typing.is_empty() => {
                self.move_things(view, pos, keys, ed, session);
            }
            Some(Drag::Handle { .. } | Drag::Body { .. }) => self.move_exactly(ed, session),
            Some(Drag::Grip { arrow, from }) => {
                let amount = if ed.typing.is_empty() {
                    let amount = arrow.drag(view, *from, pos);
                    self.pointed.is_backward = amount.unwrap_or(arrow.value) < 0.0;
                    amount
                } else {
                    let whole = if arrow.is_part { 100.0 } else { 1.0 };
                    ed.typing.value().map(|v| signed(v / whole, self.pointed.is_backward))
                };
                if let Some(amount) = amount
                    && !grip::change(ed, session, Some(amount), 0)
                {
                    self.stop();
                }
            }
            Some(Drag::Paint) => {
                session.set_gesture(true);
                paint(view, pos, false, ed, session);
            }
            Some(Drag::Reference(grabbed)) => reference::drag(grabbed, view, pos, ed, session),
            Some(Drag::Box { .. }) | None => {}
        }
        self.pointed.current = session.revision();
    }

    fn move_things(&mut self, view: &View, pos: Pos2, keys: Modifiers, ed: &mut Editor, session: &mut Session) {
        let Some(drag @ (Drag::Handle { start, .. } | Drag::Body { start, .. })) = &self.drag else { return };
        let to = ed.settings.snap_to;
        let target = self.snap.as_mut().filter(|_| is_snapping(ed, keys)).and_then(|s| s.find(view, pos, to));
        let found = self.snap.as_ref().zip(target);
        let steps = match drag {
            Drag::Handle { gizmo, .. } if ed.mesh_edit.is_some() => fine_steps(ed, keys, view, gizmo.origin),
            _ => steps(ed, keys),
        };
        let Some((change, is_on_target)) = change(drag, view, pos, steps, found) else { return };
        self.target = target.filter(|_| is_on_target);
        self.pointed.change = change;
        if let Some((way, _)) = self::change(drag, view, pos, Steps::default(), None) {
            self.pointed.way = way;
        }
        session.set_gesture(true);
        let result = apply(change, start, ed, session);
        ed.report(result);
    }

    /// Moves by the typed number, wherever the pointer is.
    fn move_exactly(&mut self, ed: &mut Editor, session: &mut Session) {
        let Some(drag @ (Drag::Handle { start, .. } | Drag::Body { start, .. })) = &self.drag else { return };
        let Some(exact) = exact(drag, self.pointed.way, &ed.typing) else { return };
        self.pointed.label = Some(exact.label);
        session.set_gesture(true);
        let result = apply(exact.change.unwrap_or(self.pointed.change), start, ed, session);
        if ed.report(result).is_none() {
            // The same number would fail in every frame.
            self.stop();
        }
    }

    /// Puts everything back to where it was before the drag.
    pub(super) fn give_up(&mut self, ed: &mut Editor, session: &mut Session) {
        match self.drag.take() {
            Some(Drag::Handle { .. } | Drag::Body { .. }) => {
                session.undo_to(self.pointed.revision);
            }
            Some(Drag::Grip { arrow, .. }) => {
                grip::change(ed, session, Some(arrow.value), 0);
            }
            _ => {}
        }
    }

    /// How far something was moved, or the number that is typed for it.
    pub(super) fn paint_amount(&self, painter: &Painter, view: &View, gizmo: &Gizmo, theme: &Theme) {
        let label = self.pointed.label.as_deref();
        if let Some(Drag::Handle { gizmo: start, .. }) = &self.drag {
            moved(painter, view, start.origin, gizmo.origin, label.is_none(), theme);
        }
        if let (Some(label), Some(at)) = (label, view.project(gizmo.origin)) {
            tag(painter, at + vec2(0.0, 26.0), label, theme);
        }
    }
}
