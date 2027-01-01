//! Shape keys in the clips of a skeleton. They have tracks like bones do, and go by their name:
//! one of them moves the keys with this name of every part of the model.

use super::{BoneId, Result, Rig};
use crate::clip::{Clip, Key};
use crate::morph::clean_value;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;

/// Bones have smaller numbers.
pub(crate) const FIRST_SHAPE: BoneId = 0x8000;

/// Endings and beginnings of names that come in pairs.
const SIDES: [[&str; 2]; 8] = [
    ["left_", "right_"],
    ["_left", "_right"],
    ["Left", "Right"],
    ["left", "right"],
    ["_L", "_R"],
    [".L", ".R"],
    ["_l", "_r"],
    ["sol", "sa\u{11f}"],
];

/// A shape key that some clip moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeTrack {
    /// Stands for it where others have the number of a bone.
    pub id: BoneId,
    pub name: String,
    /// Its value in the pose of a clip. Without one, every object has its own.
    #[serde(skip)]
    pub value: Option<f32>,
}

/// Name of the same shape key for the other side.
pub fn other_shape(name: &str) -> Option<String> {
    let swap = |from: &str, to: &str| {
        let start = name.strip_prefix(from).map(|rest| format!("{to}{rest}"));
        start.or_else(|| name.strip_suffix(from).map(|rest| format!("{rest}{to}")))
    };
    SIDES.iter().find_map(|[left, right]| swap(left, right).or_else(|| swap(right, left)))
}

/// The key that gives a shape key a value.
pub(crate) fn shape_key(frame: u32, value: f32) -> Key {
    Key { frame, turn: Quat::IDENTITY, shift: Vec3::new(clean_value(value), 0.0, 0.0), easing: Default::default() }
}

impl Rig {
    /// Shape keys that have keys in some clip.
    pub fn shapes(&self) -> &[ShapeTrack] {
        &self.shapes
    }

    pub fn shape(&self, id: BoneId) -> Option<&ShapeTrack> {
        self.shapes.iter().find(|s| s.id == id)
    }

    pub fn find_shape(&self, name: &str) -> Option<&ShapeTrack> {
        self.shapes.iter().find(|s| s.name == name)
    }

    /// Value that the pose of a clip gives to a shape key.
    pub fn shape_value(&self, name: &str) -> Option<f32> {
        self.find_shape(name)?.value
    }

    /// Name of a bone or a shape key.
    pub fn name_of(&self, id: BoneId) -> Option<&str> {
        self.get(id).map(|b| b.name.as_str()).or_else(|| self.shape(id).map(|s| s.name.as_str()))
    }

    /// Number of a shape key, which gets one if it has none yet.
    pub fn shape_id(&mut self, name: &str) -> Result<BoneId> {
        if let Some(known) = self.find_shape(name) {
            return Ok(known.id);
        }
        let taken: HashSet<BoneId> = self.shapes.iter().map(|s| s.id).collect();
        let id =
            (FIRST_SHAPE..=BoneId::MAX).find(|id| !taken.contains(id)).ok_or("a skeleton has too many shape keys")?;
        self.shapes.push(ShapeTrack { id, name: name.into(), value: None });
        Ok(id)
    }

    /// Writes the value of a shape key into a clip. The end of a clip that repeats is its start.
    /// Returns the number that stands for the shape key.
    pub fn key_shape(&mut self, clip: &str, frame: u32, name: &str, value: f32) -> Result<BoneId> {
        if !value.is_finite() {
            return Err("the value of a shape key has to be a number".into());
        }
        let id = self.shape_id(name)?;
        self.edit_clip(clip, |clip| {
            clip.put_at(id, shape_key(frame, value));
            Ok(())
        })?;
        Ok(id)
    }

    /// Gives a shape key a value in this pose, also one that no clip moves yet.
    pub fn set_shape(&mut self, name: &str, value: f32) -> Result {
        let id = self.shape_id(name)?;
        self.shapes.iter_mut().filter(|s| s.id == id).for_each(|s| s.value = Some(clean_value(value)));
        Ok(())
    }

    /// Shape keys that have another value in a changed pose, with their new values.
    pub fn changed_shapes(&self, other: &Rig) -> Vec<(String, f32)> {
        let value = |s: &ShapeTrack| s.value.filter(|v| self.shape_value(&s.name) != Some(*v));
        other.shapes.iter().filter_map(|s| Some((s.name.clone(), value(s)?))).collect()
    }

    /// Writes the value of a shape key into a clip. One that gets its first key later has its
    /// own value at the start, or it would have the new one from there on.
    pub fn key_shape_from(&mut self, clip: &str, frame: u32, name: &str, value: f32, own: f32) -> Result {
        let is_known = |rig: &Self, c: &Arc<Clip>| rig.find_shape(name).is_some_and(|s| c.track(s.id).is_some());
        if frame > 0 && !self.clip(clip).is_some_and(|c| is_known(self, c)) {
            self.key_shape(clip, 0, name, own)?;
        }
        self.key_shape(clip, frame, name, value).map(drop)
    }

    /// Adds a whole track, such as one from a file. Values are pairs of a frame and a value.
    pub fn add_shape_track(&mut self, clip: &str, name: &str, values: &[(u32, f32)]) -> Result {
        let id = self.shape_id(name)?;
        self.edit_clip(clip, |clip| {
            for &(frame, value) in values {
                clip.put(id, Key { easing: crate::clip::Easing::Linear, ..shape_key(frame, value) });
            }
            Ok(())
        })
    }

    /// Lets the clips go on with a new name, and also with the old one when it `stays`.
    pub(crate) fn rename_shape(&mut self, name: &str, new: &str, stays: bool) -> Result {
        let Some(old) = self.find_shape(name).map(|s| s.id) else { return Ok(()) };
        if !stays && self.find_shape(new).is_none() {
            self.shapes.iter_mut().filter(|s| s.id == old).for_each(|s| s.name = new.into());
            return Ok(());
        }
        let id = self.shape_id(new)?;
        self.copy_tracks(old, id);
        if !stays {
            self.delete_shape(name);
        }
        Ok(())
    }

    pub(crate) fn delete_shape(&mut self, name: &str) {
        // Their tracks go with them, see `clean_clips`.
        self.shapes.retain(|s| s.name != name);
    }

    /// The same shape key for the other side, if some clip moves it.
    pub(crate) fn shape_twin(&self, id: BoneId) -> Option<BoneId> {
        Some(self.find_shape(&other_shape(&self.shape(id)?.name)?)?.id)
    }

    /// Gives the shape keys the values of a moment of a clip.
    pub(crate) fn take_values(&mut self, clip: &Clip, frame: f32) {
        for shape in &mut self.shapes {
            shape.value = clip.shape_track(shape.id).map(|t| t.at(frame, clip.length, clip.loops).1.x);
        }
    }

    /// Forgets shape keys that no clip moves.
    pub(crate) fn clean_shapes(&mut self) {
        let clips: Vec<Arc<Clip>> = self.clips.clone();
        self.shapes.retain(|s| clips.iter().any(|c| c.track(s.id).is_some()));
    }

    pub(crate) fn validate_shapes(&self) -> Result {
        let (mut ids, mut names) = (HashSet::new(), HashSet::new());
        for shape in &self.shapes {
            let is_sound = shape.id >= FIRST_SHAPE && self.get(shape.id).is_none() && !shape.name.trim().is_empty();
            if !is_sound || !ids.insert(shape.id) || !names.insert(&shape.name) {
                return Err("the shape keys of a skeleton are damaged".into());
            }
        }
        Ok(())
    }
}
