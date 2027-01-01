//! Keyboard shortcuts. Most of them come from the list of commands.

use crate::actions::Action;
use crate::along::AlongAction;
use crate::commands::{COMMANDS, Command, SEARCH};
use crate::editor::Editor;
use crate::viewport::arrows_move_things;
use crate::widgets::end_names;
use crate::workspace::Workspace;
use eframe::egui::{Context, Event, FocusDirection, Id, Key, KeyboardShortcut, Modifiers, Popup};
use glam::Vec3;
use polyonga_core::Session;

const REDO_ALT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);

pub fn run(ctx: &Context, ed: &mut Editor, session: &Session) {
    let on = |shortcut: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(shortcut));
    // Escape takes the focus from a text field before anybody else sees the key.
    let is_typing = ctx.egui_wants_keyboard_input();
    let typing = Id::unique("a field had the keyboard");
    let was_typing = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(typing), is_typing));
    // Longer combinations first: Ctrl+Shift+S would also match Ctrl+S.
    for id in ["action.save_as", "action.save"] {
        if run_command(ed, session, Command::get(id), on) {
            end_names(ctx, true);
        }
    }
    ed.left_field = was_typing && ctx.input(|i| i.key_pressed(Key::Escape));
    if ed.dialog.is_some() || ed.draw2d.is_some() {
        return;
    }
    if on(&SEARCH) {
        ed.act(Action::Search);
    }
    if is_typing {
        return;
    }
    // Numbers for what is being dragged come first.
    ed.typing.take_keys(ctx);
    if ctx.input(|i| i.key_pressed(Key::Tab)) {
        // Tab also moves the focus to a widget, which would then get all the other keys.
        ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    if ed.typing.is_open {
        // Another tool would change what is held.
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
    if on(&REDO_ALT) {
        ed.act(Action::Redo);
    }
    let (long, short): (Vec<&Command>, Vec<&Command>) =
        COMMANDS.iter().partition(|c| c.shortcut.is_some_and(|s| s.modifiers.shift));
    // With the right button held, the letters move the camera.
    let is_flying = ctx.input(|i| i.pointer.secondary_down());
    for command in long.into_iter().chain(short).filter(|c| !is_event(c.id)) {
        let is_plain = command.shortcut.is_some_and(|s| s.modifiers.is_none());
        if !is_blocked(command, ed, session) && !(is_flying && is_plain) {
            run_command(ed, session, command, on);
        }
    }
    let key = |key: Key| on(&KeyboardShortcut::new(Modifiers::NONE, key));
    if key(Key::Backspace) {
        ed.act(Action::Delete);
    }
    // An open menu or list closes first, and so does a text field.
    if !ed.left_field && !Popup::is_any_open(ctx) && key(Key::Escape) {
        ed.act(Action::Deselect);
    }
    if let Some(placing) = &mut ed.placing {
        if key(Key::R) {
            placing.turn();
        }
        return;
    }
    if ed.along.is_some() {
        if key(Key::R) {
            ed.act(Action::Along(AlongAction::Turn));
        }
        if key(Key::Enter) {
            ed.act(Action::Along(AlongAction::Toggle));
        }
        return;
    }
    // Arrows step through the frames there, and must not move the model without a clip.
    if ed.workspace == Workspace::Animate || !arrows_move_things(ed, session) {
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

/// Returns whether the keys of the command were pressed.
fn run_command(ed: &mut Editor, session: &Session, command: &Command, on: impl Fn(&KeyboardShortcut) -> bool) -> bool {
    let is_pressed = command.shortcut.is_some_and(|s| on(&s));
    if is_pressed {
        let action = (command.action)(ed, session);
        ed.act(action);
    }
    is_pressed
}

fn is_event(id: &str) -> bool {
    matches!(id, "action.copy" | "action.cut" | "action.paste")
}

/// Some keys mean something else while a part is placed or a mesh is edited.
fn is_blocked(command: &Command, ed: &Editor, session: &Session) -> bool {
    match command.id.split_once('.') {
        Some(("mesh", name)) => {
            let is_cutting = ed.mesh_edit.as_ref().is_some_and(|e| e.is_cutting());
            let is_other = is_cutting && !name.starts_with("knife") && name != "measured_cut";
            let is_busy = ed.is_placing() || ed.sculpt.is_some() || ed.painting.is_some();
            is_other || is_busy || ed.workspace.has_bones() || command.needs.missing(ed, session).is_some()
        }
        // Play, step and key belong to the timeline.
        Some(("anim", _)) => ed.workspace != Workspace::Animate || command.needs.missing(ed, session).is_some(),
        Some(("painting", _)) => command.needs.missing(ed, session).is_some(),
        Some(("action", "hole")) => {
            let is_busy = ed.sculpt.is_some() || ed.painting.is_some() || ed.workspace.has_bones();
            is_busy || command.needs.missing(ed, session).is_some()
        }
        Some(("tool", _)) => ed.is_placing(),
        Some(("view", name)) if name != "frame" && name != "alone" => {
            ed.is_placing() || (ed.mesh_edit.is_some() && name != "orthographic")
        }
        _ => false,
    }
}
