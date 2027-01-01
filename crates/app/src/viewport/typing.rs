//! Numbers that are typed while something is dragged, for an exact amount.

use super::drag::Drag;
use super::gizmo::{Gizmo, Handle};
use crate::editor::Tool;
use eframe::egui::{Context, Event, Key};
use glam::{Mat4, Quat, Vec3};

const MOST_DIGITS: usize = 8;
const AXES: [&str; 3] = ["X", "Y", "Z"];

#[derive(Default)]
pub struct Typing {
    /// Something is held whose amount can be typed.
    pub is_open: bool,
    /// The number so far, without its sign.
    digits: String,
    is_negative: bool,
    /// Enter was pressed.
    pub is_done: bool,
    /// Escape was pressed.
    pub is_given_up: bool,
}

/// Keys that belong to the number while something is held. They have other meanings otherwise.
fn is_used(key: Key) -> bool {
    digit(key).is_some() || matches!(key, Key::Backspace | Key::Enter | Key::Escape)
}

fn digit(key: Key) -> Option<char> {
    match key {
        Key::Minus => Some('-'),
        Key::Comma => Some(','),
        Key::Period => Some('.'),
        // Digits are named after themselves.
        _ => key.name().parse::<u8>().ok().filter(|d| *d < 10).map(|d| char::from(b'0' + d)),
    }
}

impl Typing {
    /// Collects the keys of this frame before they are taken for shortcuts.
    pub fn take_keys(&mut self, ctx: &Context) {
        if !self.is_open {
            return;
        }
        ctx.input_mut(|i| {
            i.events.retain(|event| match event {
                Event::Text(text) => {
                    text.chars().for_each(|c| self.add(c));
                    false
                }
                Event::Key { key, pressed, modifiers, .. } if is_used(*key) => {
                    match key {
                        _ if !pressed => {}
                        Key::Enter => self.is_done = true,
                        Key::Escape => self.is_given_up = true,
                        Key::Backspace if self.digits.is_empty() => self.is_negative = false,
                        Key::Backspace => drop(self.digits.pop()),
                        // With Ctrl, which switches snapping off, keys make no text.
                        key if modifiers.command => digit(*key).into_iter().for_each(|c| self.add(c)),
                        _ => {}
                    }
                    false
                }
                _ => true,
            });
        });
    }

    fn add(&mut self, c: char) {
        let has_point = self.digits.contains([',', '.']);
        match c {
            '-' => self.is_negative = !self.is_negative,
            ',' | '.' if !has_point => self.digits.push(c),
            '0'..='9' if self.digits.len() < MOST_DIGITS => self.digits.push(c),
            _ => {}
        }
    }

    /// Without a number, things follow the pointer.
    pub fn is_empty(&self) -> bool {
        self.digits.is_empty() && !self.is_negative
    }

    /// `None` while the number is not complete, such as after a minus sign.
    pub fn value(&self) -> Option<f32> {
        let value: f32 = self.digits.replace(',', ".").parse().ok()?;
        Some(if self.is_negative { -value } else { value })
    }

    /// The number as it was typed, turned around for the negative direction.
    fn text(&self, is_backward: bool) -> String {
        let sign = if self.is_negative != is_backward { "-" } else { "" };
        format!("{sign}{}", self.digits)
    }
}

/// What a typed number means for a drag.
pub struct Exact {
    /// Change in the world since the start; `None` while the number is not complete.
    pub change: Option<Mat4>,
    /// Such as "X 1,25 m".
    pub label: String,
}

/// The number counts in the direction in which the pointer went, which is known from the
/// change that it made before.
pub fn exact(drag: &Drag, pointed: Mat4, typing: &Typing) -> Option<Exact> {
    let value = typing.value();
    let (axes, choices) = match drag {
        Drag::Handle { gizmo, handle, .. } if gizmo.tool == Tool::Rotate => {
            let Handle::Axis(a) = *handle else { return None };
            let turn = Quat::from_mat4(&pointed);
            let is_backward = turn.xyz().dot(gizmo.axes[a]) * turn.w < 0.0;
            let change = value.map(|v| gizmo.turned(a, signed(v, is_backward).to_radians()));
            return Some(Exact { change, label: format!("{} {}\u{b0}", AXES[a], typing.text(is_backward)) });
        }
        Drag::Handle { gizmo, handle, .. } if gizmo.tool == Tool::Scale => return Some(scaled(gizmo, *handle, typing)),
        Drag::Handle { gizmo, handle, .. } => {
            let choices = match *handle {
                Handle::Axis(a) => vec![a],
                Handle::Plane(a) => (0..3).filter(|&i| i != a).collect(),
                Handle::Center => vec![0, 1, 2],
            };
            (gizmo.axes, choices)
        }
        Drag::Body { .. } => ([Vec3::X, Vec3::Y, Vec3::Z], vec![0, 1, 2]),
        _ => return None,
    };
    let way = |a: usize| pointed.w_axis.truncate().dot(axes[a]);
    // The last one of equal ways would win, but without any movement the first one is meant.
    let a = choices.into_iter().rev().max_by(|a, b| way(*a).abs().total_cmp(&way(*b).abs()))?;
    let is_backward = way(a) < 0.0;
    let change = value.map(|v| Mat4::from_translation(axes[a] * signed(v, is_backward)));
    Some(Exact { change, label: format!("{} {} m", AXES[a], typing.text(is_backward)) })
}

pub fn signed(value: f32, is_backward: bool) -> f32 {
    if is_backward { -value } else { value }
}

/// Sizes are typed as a factor, so 2 makes things twice as large.
fn scaled(gizmo: &Gizmo, handle: Handle, typing: &Typing) -> Exact {
    let scale = |factor: f32| match handle {
        Handle::Axis(a) => Vec3::from_array(std::array::from_fn(|i| if i == a { factor } else { 1.0 })),
        _ => Vec3::splat(factor),
    };
    // Nothing can be made of a size of zero, which is also how 0,5 begins.
    let factor = typing.value().map(f32::abs).filter(|f| *f >= 0.001);
    let name = if let Handle::Axis(a) = handle { AXES[a] } else { "" };
    let label = format!("{name} \u{d7} {}", typing.digits).trim_start().to_owned();
    Exact { change: factor.map(|f| gizmo.scaled(scale(f))), label }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Typing {
        let mut typing = Typing::default();
        text.chars().for_each(|c| typing.add(c));
        typing
    }

    #[test]
    fn numbers_are_read_with_comma_or_point() {
        assert_eq!(typed("1,25").value(), Some(1.25));
        assert_eq!(typed("1.25").value(), Some(1.25));
        assert_eq!(typed("5-").value(), Some(-5.0));
        assert_eq!(typed("1,2.5").value(), Some(1.25), "only one point counts");
        assert_eq!(typed(",5").value(), Some(0.5));
        assert_eq!(typed("abc").value(), None);
        assert_eq!(typed("-").value(), None);
        assert!(typed("--").is_empty() && !typed("-").is_empty());
    }

    #[test]
    fn numbers_follow_the_direction_of_the_pointer() {
        let gizmo = |tool| Gizmo::new(tool, Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY);
        let start = || super::super::drag::Start::Objects(Vec::new());
        let handle = |tool, handle| Drag::Handle { gizmo: gizmo(tool), handle, from: Vec3::ZERO, start: start() };
        let moved = |drag: &Drag, way: Vec3, text: &str| {
            let exact = exact(drag, Mat4::from_translation(way), &typed(text)).unwrap();
            (exact.change.unwrap().w_axis.truncate(), exact.label)
        };
        let axis = handle(Tool::Move, Handle::Axis(0));
        assert_eq!(moved(&axis, Vec3::ZERO, "1,5"), (Vec3::X * 1.5, "X 1,5 m".into()));
        assert_eq!(moved(&axis, Vec3::NEG_X, "1,5"), (Vec3::X * -1.5, "X -1,5 m".into()));
        assert_eq!(moved(&axis, Vec3::NEG_X, "-1,5"), (Vec3::X * 1.5, "X 1,5 m".into()));
        let plane = handle(Tool::Move, Handle::Plane(1));
        assert_eq!(moved(&plane, Vec3::new(0.2, 9.0, -0.4), "2").0, Vec3::Z * -2.0);
        assert_eq!(moved(&Drag::Body { from: Vec3::ZERO, start: start() }, Vec3::ZERO, "2").0, Vec3::X * 2.0);

        let turn = handle(Tool::Rotate, Handle::Axis(1));
        let before = gizmo(Tool::Rotate).turned(1, -0.3);
        let exact_turn = exact(&turn, before, &typed("90")).unwrap();
        assert_eq!(exact_turn.label, "Y -90\u{b0}");
        let wanted = gizmo(Tool::Rotate).turned(1, -std::f32::consts::FRAC_PI_2);
        assert!(exact_turn.change.unwrap().abs_diff_eq(wanted, 1e-6));

        let size = handle(Tool::Scale, Handle::Center);
        assert!(exact(&size, Mat4::IDENTITY, &typed("0")).unwrap().change.is_none());
        let twice = exact(&size, Mat4::IDENTITY, &typed("2")).unwrap();
        assert_eq!(twice.label, "\u{d7} 2");
        assert_eq!(twice.change.unwrap().transform_point3(Vec3::ZERO), Vec3::new(-1.0, -2.0, -3.0));
    }
}
