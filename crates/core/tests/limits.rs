//! The announced limits are those that building a shape really has.

use polyonga_core::geometry::limits::Limit;
use polyonga_core::geometry::{Mesh, Modifier, Shape};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn is_same(a: &Mesh, b: &Mesh) -> bool {
    let is_close = |(a, b): (&glam::Vec3, &glam::Vec3)| a.distance(*b) < 1e-3;
    a.faces == b.faces && a.positions.len() == b.positions.len() && a.positions.iter().zip(&b.positions).all(is_close)
}

/// Compares the mesh at each limit with the ones beyond it and well inside of it.
fn check<T: DeserializeOwned>(settings: &Value, limits: Vec<Limit>, build: impl Fn(T) -> Mesh) {
    for (name, low, high) in limits {
        let old = &settings[name];
        let is_whole = old.is_u64() || matches!(name, "rounds" | "levels");
        let with = |value: f32| {
            let number = if is_whole { json!(value as u32) } else { json!(value) };
            let mut settings = settings.clone();
            settings[name] = if old.is_array() { json!([number, number, number]) } else { number };
            build(serde_json::from_value(settings).unwrap())
        };
        if high.is_finite() {
            assert!(is_same(&with(high), &with(high * 3.0 + 1.0)), "{settings}: {name} above {high}");
        }
        if !(is_whole && low < 1.0) {
            let below = if is_whole { low - 1.0 } else { low - 3.0 };
            assert!(is_same(&with(low), &with(below)), "{settings}: {name} below {low}");
        }
        assert!(old.is_null() || !is_same(&with(low), &with(high.min(low + 5.0))), "{settings}: {name} does nothing");
    }
}

#[test]
fn shapes_are_cut_off_at_their_limits() {
    for shape in Shape::all() {
        check(&serde_json::to_value(&shape).unwrap(), shape.limits(), |s: Shape| s.build());
    }
}

#[test]
fn modifiers_are_cut_off_at_their_limits() {
    let cube = Shape::Box(Default::default()).build();
    for modifier in Modifier::all() {
        check(&serde_json::to_value(&modifier).unwrap(), modifier.limits(), |m: Modifier| m.apply(cube.clone()));
    }
}

#[test]
fn default_settings_are_within_their_limits() {
    let every = Shape::all().into_iter().map(|s| (serde_json::to_value(&s).unwrap(), s.limits()));
    for (settings, limits) in
        every.chain(Modifier::all().into_iter().map(|m| (serde_json::to_value(&m).unwrap(), m.limits())))
    {
        for (name, low, high) in limits {
            let numbers = settings[name].as_array().cloned().unwrap_or(vec![settings[name].clone()]);
            for number in numbers.iter().filter_map(Value::as_f64) {
                assert!((f64::from(low)..=f64::from(high)).contains(&number), "{settings}: {name}");
            }
        }
    }
}
