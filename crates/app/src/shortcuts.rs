//! Keyboard shortcuts. Most of them come from the list of commands.

use crate::actions::Action;
use crate::commands::{COMMANDS, Command, SEARCH};
use crate::editor::Editor;
use crate::workspace::Workspace;
use eframe::egui::{Context, Event, FocusDirection, Key, KeyboardShortcut, Modifiers, Popup};
use glam::Vec3;
use polyonga_core::Session;

const REDO_ALT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);

pub fn run(ctx: &Context, ed: &mut Editor, session: &Session) {
    let on = |shortcut: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(shortcut));
    // Longer combinations first: Ctrl+Shift+S would also match Ctrl+S.
    for id in ["action.save_as", "action.save"] {
        run_command(ed, session, Command::get(id), on);
    }
    if ed.dialog.is_some() || ed.draw2d.is_some() {
        return;
    }
    if on(&SEARCH) {
        ed.act(Action::Search);
    }
    if ctx.egui_wants_keyboard_input() {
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
    if ctx.input(|i| i.key_pressed(Key::Tab)) {
        // Tab also moves the focus to a widget, which would then get all the other keys.
        ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    if on(&REDO_ALT) {
        ed.act(Action::Redo);
    }
    let (long, short): (Vec<&Command>, Vec<&Command>) =
        COMMANDS.iter().partition(|c| c.shortcut.is_some_and(|s| s.modifiers.shift));
    for command in long.into_iter().chain(short).filter(|c| !is_event(c.id)) {
        if !is_blocked(command, ed, session) {
            run_command(ed, session, command, on);
        }
    }
    let key = |key: Key| on(&KeyboardShortcut::new(Modifiers::NONE, key));
    if key(Key::Backspace) {
        ed.act(Action::Delete);
    }
    // An open menu or list closes first.
    if !Popup::is_any_open(ctx) && key(Key::Escape) {
        ed.act(Action::Deselect);
    }
    if let Some(placing) = &mut ed.placing {
        if key(Key::R) {
            placing.turn();
        }
        return;
    }
    // Arrows step through the frames there, and must not move the model without a clip.
    if ed.workspace == Workspace::Animate {
        return;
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
}

fn run_command(ed: &mut Editor, session: &Session, command: &Command, on: impl Fn(&KeyboardShortcut) -> bool) {
    if command.shortcut.is_some_and(|s| on(&s)) {
        let action = (command.action)(ed, session);
        ed.act(action);
    }
}

fn is_event(id: &str) -> bool {
    matches!(id, "action.copy" | "action.cut" | "action.paste")
}

/// Some keys mean something else while a part is placed or a mesh is edited.
fn is_blocked(command: &Command, ed: &Editor, session: &Session) -> bool {
    match command.id.split_once('.') {
        Some(("mesh", name)) => {
            let is_cutting = ed.mesh_edit.as_ref().is_some_and(|e| e.knife.is_some());
            let is_other = is_cutting && !name.starts_with("knife");
            is_other || ed.placing.is_some() || command.needs.missing(ed, session).is_some()
        }
        // Play, step and key belong to the timeline.
        Some(("anim", _)) => ed.workspace != Workspace::Animate || command.needs.missing(ed, session).is_some(),
        Some(("tool", _)) => ed.placing.is_some(),
        Some(("view", name)) if name != "frame" => {
            ed.placing.is_some() || (ed.mesh_edit.is_some() && name != "orthographic")
        }
        _ => false,
    }
}
