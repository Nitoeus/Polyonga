//! Changes projects and part kits of older versions so that they keep their look.

use serde_json::{Map, Value};

/// Newest version of project files that this program can read.
pub const NEWEST: u32 = 8;
/// Version of projects with linked copies, texts or pictures to model after, but without the
/// lines of rows and without shape keys.
pub const LINKED: u32 = 7;
/// Version of projects with clips, but without linked copies and pictures to model after.
pub const MOVING: u32 = 6;
/// Version of projects with painted weights or saved poses, but without clips.
pub const POSED: u32 = 5;
/// Version of projects with bones, but without all of these.
pub const RIGGED: u32 = 4;
/// Version of projects with paint, whose surface older programs would lose.
pub const PAINTED: u32 = 3;
/// Version of kits and of projects without paint and bones. Older programs can still open them.
pub const VERSION: u32 = 2;

pub fn upgrade(value: &mut Value, from: u32) {
    if from < 2 {
        keep_bevels(value);
    }
}

/// Version 2 rounds edges in another way. Bevels made before keep the first one.
fn keep_bevels(value: &mut Value) {
    match value {
        Value::Array(list) => list.iter_mut().for_each(keep_bevels),
        Value::Object(map) => {
            if is_bevel(map) {
                map.insert("classic".into(), Value::Bool(true));
            }
            map.values_mut().for_each(keep_bevels);
        }
        _ => {}
    }
}

fn is_bevel(map: &Map<String, Value>) -> bool {
    map.get("type").and_then(Value::as_str) == Some("bevel") && map.contains_key("width")
}
