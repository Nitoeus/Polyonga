//! What the tools tell about clips.

use super::describe::short;
use glam::{EulerRot, Vec3};
use polyonga_core::{Clip, Rig};
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// Every clip without its keys.
pub(super) fn list(rig: &Rig) -> Value {
    let one = |c: &Arc<Clip>| json!({ "name": c.name, "length": c.length, "rate": c.rate, "loops": c.loops });
    rig.clips().iter().map(one).collect()
}

pub(super) fn describe(rig: &Rig, clip: &Clip) -> Value {
    let mut tracks = Map::new();
    for bone in rig.bones() {
        let Some(track) = clip.track(bone.id) else { continue };
        let keys = track.keys().iter().map(|key| {
            let (y, x, z) = key.turn.to_euler(EulerRot::YXZ);
            let angles = Vec3::new(x, y, z).map(|a| a.to_degrees() + 0.0);
            let mut out = json!({ "frame": key.frame, "angles": short(angles), "easing": key.easing.kind() });
            if key.shift != Vec3::ZERO {
                out["shift"] = json!(short(key.shift));
            }
            out
        });
        tracks.insert(bone.name.clone(), keys.collect());
    }
    let mut out =
        json!({ "name": clip.name, "length": clip.length, "rate": clip.rate, "loops": clip.loops, "keys": tracks });
    if clip.loops {
        out["seam"] = seam(rig, clip);
    }
    out
}

/// What can be seen where the clip repeats.
fn seam(rig: &Rig, clip: &Clip) -> Value {
    let seam = clip.seam();
    if seam.is_smooth() {
        return json!("smooth");
    }
    let mut out = Map::new();
    for (kind, worst) in [("degrees", seam.turn), ("meters", seam.shift), ("speed", seam.jolt)] {
        if let Some((bone, value)) = worst {
            let name = rig.get(bone).map(|b| b.name.as_str());
            out.insert(kind.into(), json!({ "bone": name, "value": (value * 1000.0).round() / 1000.0 }));
        }
    }
    out.into()
}

/// Lists the clips when there is none with this name.
pub(super) fn known(rig: &Rig, name: &str) -> Result<(), String> {
    if rig.clip(name).is_some() {
        return Ok(());
    }
    let names: Vec<_> = rig.clips().iter().map(|c| c.name.as_str()).collect();
    let others = if names.is_empty() { "none yet".to_owned() } else { format!("only {}", names.join(", ")) };
    Err(format!("there is no clip '{name}', {others}; use create to make it"))
}
