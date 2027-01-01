//! Shape keys: other forms of a mesh, such as a smile, that are mixed by values.

use super::limits::check_number;
use glam::Vec3;
use polyonga_core::geometry::{Axis, MeshOp};
use polyonga_core::morph::clean_value;
use polyonga_core::{Document, Morph, Object, ObjectId, Session};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What an edit does with a whole shape key, after it changed its form.
#[derive(Default)]
pub(super) struct KeyChange<'a> {
    pub mirror: Option<&'a str>,
    /// Across which the copy is mirrored.
    pub axis: Option<Axis>,
    pub rename: Option<&'a str>,
    pub delete: bool,
}

impl KeyChange<'_> {
    pub fn is_some(&self) -> bool {
        self.mirror.is_some() || self.rename.is_some() || self.delete
    }

    pub fn apply(&self, steps: &mut Session, id: ObjectId, key: &str) -> Result<(), String> {
        if let Some(new) = self.mirror {
            steps.edit(|doc| doc.mirror_morph(id, key, new, self.axis.unwrap_or(Axis::X)))?;
        }
        if let Some(new) = self.rename {
            steps.edit(|doc| doc.rename_morph(id, key, new))?;
        }
        if self.delete { steps.edit(|doc| doc.delete_morph(id, key)) } else { Ok(()) }
    }
}

/// Every key with its value and how many points it moves.
pub(super) fn describe(object: &Object) -> Value {
    let one = |key: &Morph| {
        let moved = key.moves.iter().filter(|m| **m != Vec3::ZERO).count();
        let mut out = json!({ "name": key.name, "value": key.value, "moved_points": moved });
        if object.active_morph() == Some(&key.name) {
            out["edited_by_user"] = json!(true);
        }
        out
    };
    object.morphs().iter().map(one).collect()
}

/// Lists the shape keys when there is none with this name.
pub(super) fn known<'a>(mut names: impl Iterator<Item = &'a str> + Clone, name: &str) -> Result<(), String> {
    if names.clone().any(|n| n == name) {
        return Ok(());
    }
    let others = names.clone().collect::<Vec<_>>().join(", ");
    let others = if names.next().is_none() { "none yet".to_owned() } else { format!("only {others}") };
    Err(format!("there is no shape key '{name}', {others}; shape_key of edit_mesh or sculpt makes one"))
}

pub(super) fn known_in(doc: &Document, id: ObjectId, name: &str) -> Result<(), String> {
    known(doc.require(id)?.morphs().iter().map(|k| k.name.as_str()), name)
}

/// Values outside of the range would quietly be changed.
pub(super) fn check_value(name: &str, value: f32) -> Result<(), String> {
    let most = f64::from(clean_value(f32::MAX));
    check_number(&format!("the value of '{name}'"), value.into(), -most, most)
}

pub(super) fn set_values(doc: &mut Document, id: ObjectId, values: &BTreeMap<String, f32>) -> Result<(), String> {
    values.iter().try_for_each(|(name, &value)| {
        known_in(doc, id, name)?;
        check_value(name, value)?;
        doc.set_morph(id, name, value)
    })
}

/// Some steps would also change the rest, or mix it up with the key.
pub(super) fn check_op(op: &MeshOp) -> Result<(), String> {
    match op {
        MeshOp::MirrorHalf { .. } => {
            Err("mirror_half does not work on a shape key; use symmetry, or mirror_key for a copy".into())
        }
        MeshOp::PaintFaces { .. } | MeshOp::FlipFaces { .. } | MeshOp::MarkEdges { .. } => {
            Err("this is the same for all shape keys; do it without shape_key".into())
        }
        _ => Ok(()),
    }
}

/// Ends the editing of any key, so that the object is at rest. Returns the key that the user
/// was editing.
pub(super) fn leave(steps: &mut Session, id: ObjectId) -> Result<Option<String>, String> {
    let before = steps.doc().require(id)?.active_morph().map(str::to_owned);
    steps.edit(|doc| doc.edit_morph(id, None))?;
    Ok(before)
}

/// Lets the next steps change one key, which is made when it does not exist yet.
pub(super) fn begin(steps: &mut Session, id: ObjectId, key: &str) -> Result<(), String> {
    if known_in(steps.doc(), id, key).is_err() {
        steps.edit(|doc| doc.add_morph(id, key))?;
    }
    steps.edit(|doc| doc.edit_morph(id, Some(key)))
}

/// Lets the user go on with the key from before, if there still is one.
pub(super) fn give_back(steps: &mut Session, id: ObjectId, before: Option<&str>) -> Result<(), String> {
    let before = before.filter(|key| known_in(steps.doc(), id, key).is_ok());
    steps.edit(|doc| doc.edit_morph(id, before))
}
