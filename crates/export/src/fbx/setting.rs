//! Settings of objects, each with its kind.

use super::node::Node;
use glam::DVec3;

fn setting(name: &str, kind: &str, more: &str, flags: &str) -> Node {
    Node::of("P", name).value(kind).value(more).value(flags)
}

pub(super) fn whole(name: &str, value: i32) -> Node {
    setting(name, "int", "Integer", "").value(value)
}

pub(super) fn choice(name: &str, value: i32) -> Node {
    setting(name, "enum", "", "").value(value)
}

pub(super) fn flag(name: &str, is_on: bool) -> Node {
    setting(name, "bool", "", "").value(i32::from(is_on))
}

pub(super) fn double(name: &str, value: f64) -> Node {
    setting(name, "double", "Number", "").value(value)
}

pub(super) fn time(name: &str, value: i64) -> Node {
    setting(name, "KTime", "Time", "").value(value)
}

pub(super) fn text(name: &str, value: &str) -> Node {
    setting(name, "KString", "", "").value(value)
}

/// A number that clips could change.
pub(super) fn number(name: &str, value: f32) -> Node {
    setting(name, "Number", "", "A").value(f64::from(value))
}

pub(super) fn color(name: &str, value: [f32; 3]) -> Node {
    let [r, g, b] = value.map(f64::from);
    setting(name, "Color", "", "A").value(r).value(g).value(b)
}

/// Says that an object is not drawn.
pub(super) fn hidden() -> Node {
    setting("Visibility", "Visibility", "", "A").value(0.0)
}

/// Place, rotation or scale, which are their own kinds.
pub(super) fn vector(name: &str, value: DVec3) -> Node {
    setting(name, name, "", "A").value(value.x).value(value.y).value(value.z)
}
