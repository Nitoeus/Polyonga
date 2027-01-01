//! Tells about numbers that cannot be used, instead of quietly changing them.

use super::schema::definitions;
use polyonga_core::ObjectSpec;
use polyonga_core::geometry::limits::Limit;
use polyonga_core::geometry::{MeshOp, Modifier, Shape};
use serde::Serialize;
use serde_json::Value;

/// Keeps rounded numbers such as 0.33333 usable.
const SLACK: f64 = 0.0005;

/// Compares arguments with the numbers in the schema of the tool.
pub(super) fn check_args(name: &str, args: &Value) -> Result<(), String> {
    definitions().iter().find(|t| t.name == name).map_or(Ok(()), |tool| check_value(&tool.input, args, ""))
}

fn check_value(schema: &Value, value: &Value, place: &str) -> Result<(), String> {
    match value {
        Value::Number(n) => {
            let bound = |key: &str, open: f64| schema[key].as_f64().unwrap_or(open);
            let (low, high) = (bound("minimum", f64::NEG_INFINITY), bound("maximum", f64::INFINITY));
            check_number(place, n.as_f64().unwrap_or_default(), low, high)
        }
        Value::Array(items) => {
            let (count, bound) = (items.len() as u64, |key: &str| schema[key].as_u64());
            if bound("minItems").is_some_and(|least| count < least) {
                return Err(format!("{place} must not be empty"));
            }
            if let Some(most) = bound("maxItems").filter(|&most| count > most) {
                return Err(format!("{place} can have up to {most} entries, not {count}"));
            }
            let mut items = items.iter().enumerate();
            items.try_for_each(|(i, item)| check_value(&schema["items"], item, &format!("{place}[{i}]")))
        }
        Value::Object(map) => map.iter().try_for_each(|(key, value)| {
            let place = if place.is_empty() { key.clone() } else { format!("{place}.{key}") };
            check_value(&schema["properties"][key], value, &place)
        }),
        _ => Ok(()),
    }
}

pub(super) fn check_number(place: &str, value: f64, low: f64, high: f64) -> Result<(), String> {
    if (low - SLACK..=high + SLACK).contains(&value) {
        return Ok(());
    }
    let short = |n: f64| (n * 1000.0).round() / 1000.0;
    let (low, high, value) = (short(low), short(high), short(value));
    Err(if high.is_infinite() {
        format!("{place} has to be at least {low}, not {value}")
    } else {
        format!("{place} has to be between {low} and {high}, not {value}")
    })
}

/// `what` names the shape or step in the message.
fn check_settings(settings: &impl Serialize, limits: &[Limit], what: &str) -> Result<(), String> {
    if limits.is_empty() {
        return Ok(());
    }
    let settings = serde_json::to_value(settings).map_err(|e| format!("could not read the settings: {e}"))?;
    limits.iter().try_for_each(|&(name, low, high)| {
        let place = format!("{name} of the {what}");
        let check = |n: &Value| check_number(&place, n.as_f64().unwrap_or_default(), low.into(), high.into());
        match &settings[name] {
            Value::Array(numbers) => numbers.iter().try_for_each(check),
            number @ Value::Number(_) => check(number),
            _ => Ok(()),
        }
    })
}

pub(super) fn check_shape(shape: &Shape) -> Result<(), String> {
    check_settings(shape, &shape.limits(), shape.kind())
}

pub(super) fn check_modifiers(modifiers: &[Modifier]) -> Result<(), String> {
    modifiers.iter().try_for_each(|m| check_settings(m, &m.limits(), &format!("{} modifier", m.kind())))
}

pub(super) fn check_op(op: &MeshOp) -> Result<(), String> {
    check_settings(op, &op.limits(), "operation")
}

/// A new object with everything below it.
pub(super) fn check_spec(spec: &ObjectSpec) -> Result<(), String> {
    let named = |e: String| if spec.name.is_empty() { e } else { format!("'{}': {e}", spec.name) };
    spec.shape.iter().try_for_each(check_shape).map_err(named)?;
    check_modifiers(&spec.modifiers).map_err(named)?;
    check_number("smooth", f64::from(spec.smooth.unwrap_or_default()), 0.0, 180.0).map_err(named)?;
    let mut below = [&spec.children, &spec.cut, &spec.join, &spec.intersect].into_iter().flatten();
    // The closest object with a name tells best where to look.
    below.try_for_each(check_spec).map_err(|e| if e.starts_with('\'') { e } else { named(e) })
}
