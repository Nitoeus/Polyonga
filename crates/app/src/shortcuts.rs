//! Keyboard shortcuts.

use crate::actions::Action;
use crate::editor::{Editor, Tool};
use crate::mesh_edit::Element;
use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use glam::Vec3;
use polyonga_core::geometry::MeshOp;

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// Shortcuts with a modifier, also shown in the menus.
pub const NEW: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::N);
pub const OPEN: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::O);
pub const SAVE: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::S);
pub const SAVE_AS: KeyboardShortcut = KeyboardShortcut::new(CTRL_SHIFT, Key::S);
pub const UNDO: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::Z);
pub const REDO: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::Y);
const REDO_ALT: KeyboardShortcut = KeyboardShortcut::new(CTRL_SHIFT, Key::Z);
pub const DUPLICATE: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::D);
pub const GROUP: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::G);
pub const UNGROUP: KeyboardShortcut = KeyboardShortcut::new(CTRL_SHIFT, Key::G);
pub const SELECT_ALL: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::A);
pub const COPY: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::C);
pub const CUT: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::X);
pub const PASTE: KeyboardShortcut = KeyboardShortcut::new(CTRL, Key::V);
pub const DELETE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Delete);
pub const FRAME: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F);
pub const EDIT_MESH: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Tab);
pub const FRONT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Num1);
pub const RIGHT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Num3);
pub const TOP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Num7);

pub fn run(ctx: &Context, ed: &mut Editor) {
    if ctx.input_mut(|i| i.consume_shortcut(&SAVE_AS)) {
        ed.act(Action::SaveAs);
    } else if ctx.input_mut(|i| i.consume_shortcut(&SAVE)) {
        ed.act(Action::Save);
    }
    if ctx.egui_wants_keyboard_input() || ed.dialog.is_some() || ed.draw2d.is_some() {
        return;
    }
    // The system turns these three combinations into events of their own.
    for event in ctx.input(|i| i.events.clone()) {
        match event {
            Event::Copy => ed.act(Action::Copy),
            Event::Cut => ed.act(Action::Cut),
            Event::Paste(text) => ed.act(Action::Paste(text)),
            _ => {}
        }
    }
    let on = |shortcut: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&shortcut));
    // Longer combinations first: Ctrl+Shift+Z would also match Ctrl+Z.
    let commands = [
        (REDO_ALT, Action::Redo),
        (UNGROUP, Action::Ungroup),
        (NEW, Action::New),
        (OPEN, Action::Open),
        (UNDO, Action::Undo),
        (REDO, Action::Redo),
        (DUPLICATE, Action::Duplicate),
        (GROUP, Action::Group),
        (SELECT_ALL, Action::SelectAll),
        (DELETE, Action::Delete),
        (KeyboardShortcut::new(Modifiers::NONE, Key::Backspace), Action::Delete),
        (FRAME, Action::Frame),
        (EDIT_MESH, Action::ToggleMeshEdit),
    ];
    for (shortcut, action) in commands {
        if on(shortcut) {
            ed.act(action);
        }
    }
    let key = |key: Key| on(KeyboardShortcut::new(Modifiers::NONE, key));
    if key(Key::Escape) {
        ed.act(Action::Deselect);
    }
    if let Some(placing) = &mut ed.placing {
        if key(Key::R) {
            placing.turn();
        }
        return;
    }
    for (letter, tool) in [Key::Q, Key::W, Key::E, Key::R, Key::B].into_iter().zip(Tool::ALL) {
        if key(letter) {
            ed.act(Action::SetTool(tool));
        }
    }
    for (arrow, direction) in [
        (Key::ArrowLeft, Vec3::NEG_X),
        (Key::ArrowRight, Vec3::X),
        (Key::ArrowUp, Vec3::NEG_Z),
        (Key::ArrowDown, Vec3::Z),
        (Key::PageUp, Vec3::Y),
        (Key::PageDown, Vec3::NEG_Y),
    ] {
        if key(arrow) {
            ed.act(Action::Nudge(direction));
        }
    }
    if key(Key::Num5) {
        ed.act(Action::ToggleProjection);
    }
    if let Some(edit) = &ed.mesh_edit {
        let faces: Vec<usize> = edit.faces.iter().copied().collect();
        for (digit, element) in [Key::Num1, Key::Num2, Key::Num3].into_iter().zip(Element::ALL) {
            if key(digit) {
                ed.act(Action::SetElement(element));
            }
        }
        if key(Key::X) && !faces.is_empty() {
            ed.act(Action::Mesh(MeshOp::ExtrudeFaces { faces: faces.clone(), distance: 0.25 }));
        }
        if key(Key::I) && !faces.is_empty() {
            ed.act(Action::Mesh(MeshOp::InsetFaces { faces, amount: 0.1 }));
        }
    } else {
        // While a mesh is edited, the digits choose points, edges and faces.
        for (shortcut, yaw, pitch) in [(FRONT, 0.0, 0.0), (RIGHT, 90.0, 0.0), (TOP, 0.0, 89.0)] {
            if on(shortcut) {
                ed.act(Action::Look(yaw, pitch));
            }
        }
    }
}
