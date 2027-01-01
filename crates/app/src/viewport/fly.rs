//! Moving through the scene with the keyboard.

use crate::editor::Editor;
use eframe::egui::{Key, Popup, Response, Ui};
use glam::Vec3;
use polyonga_core::Session;

/// Part of the distance to the model that the camera moves in a second.
const SPEED: f32 = 0.9;
const FAST: f32 = 3.0;

/// Direction with the keys that move there: to the right, up and forward.
const FLY: [(Key, Vec3); 6] = [
    (Key::D, Vec3::X),
    (Key::A, Vec3::NEG_X),
    (Key::E, Vec3::Y),
    (Key::Q, Vec3::NEG_Y),
    (Key::W, Vec3::Z),
    (Key::S, Vec3::NEG_Z),
];

/// Without a selection the arrows have nothing to move, so they move the view.
const ARROWS: [(Key, Vec3); 6] = [
    (Key::ArrowRight, Vec3::X),
    (Key::ArrowLeft, Vec3::NEG_X),
    (Key::PageUp, Vec3::Y),
    (Key::PageDown, Vec3::NEG_Y),
    (Key::ArrowUp, Vec3::Z),
    (Key::ArrowDown, Vec3::NEG_Z),
];

/// True when the arrows have something that they can move.
pub fn arrows_move_things(ed: &Editor, session: &Session) -> bool {
    match &ed.mesh_edit {
        Some(edit) => !edit.is_empty() && !edit.is_cutting(),
        None => !session.selection.is_empty(),
    }
}

fn pressed(ui: &Ui, keys: &[(Key, Vec3)]) -> Vec3 {
    ui.input(|i| keys.iter().filter(|(key, _)| i.key_down(*key)).map(|(_, way)| *way).sum())
}

/// Moves the camera while keys are down. Returns whether it flies with the right button held,
/// which then looks around from the camera instead of turning around the model.
pub fn update(ui: &Ui, response: &Response, ed: &mut Editor, session: &Session) -> bool {
    let is_blocked = ed.dialog.is_some() || ed.draw2d.is_some() || Popup::is_any_open(ui.ctx());
    let (command, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
    if is_blocked || command || ui.ctx().egui_wants_keyboard_input() {
        return false;
    }
    let is_held = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.secondary_down());
    let fly = if is_held { pressed(ui, &FLY) } else { Vec3::ZERO };
    let has_arrows = !ed.workspace.has_bones() && !ed.is_placing() && !arrows_move_things(ed, session);
    let walk = if has_arrows { pressed(ui, &ARROWS) } else { Vec3::ZERO };
    if fly == Vec3::ZERO && walk == Vec3::ZERO {
        return false;
    }
    // A long pause, such as the first picture after a while, must not become a jump.
    let time = ui.input(|i| i.stable_dt).min(0.1);
    let step = SPEED * if shift { FAST } else { 1.0 } * time;
    ed.camera.travel(fly.normalize_or_zero() * step, false);
    ed.camera.travel(walk.normalize_or_zero() * step, true);
    ui.ctx().request_repaint();
    fly != Vec3::ZERO
}
