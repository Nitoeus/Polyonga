//! Changes of the keys of a clip: those of bones, and values of shape keys.

use super::rig::find;
use super::shape_keys;
use glam::{EulerRot, Quat, Vec3};
use polyonga_core::clip::Easing;
use polyonga_core::rig::{RigSpace, other_shape};
use polyonga_core::{BoneId, Clip, Document, KeyId, ObjectId, Rig};
use serde::Deserialize;
use std::collections::BTreeMap;

/// What changes of a clip need to know about the model around the skeleton.
pub(super) struct Model {
    pub space: RigSpace,
    /// Names of the shape keys of all parts.
    pub shape_keys: Vec<String>,
}

impl Model {
    pub fn new(doc: &Document, root: ObjectId) -> Self {
        let names = doc.morph_names(root).into_keys().map(str::to_owned);
        Self { space: doc.rig_space(root), shape_keys: names.collect() }
    }

    fn names(&self) -> impl Iterator<Item = &str> + Clone {
        self.shape_keys.iter().map(String::as_str)
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Change {
    Key(NewKey),
    Move {
        #[serde(flatten)]
        keys: Keys,
        by: i32,
    },
    Copy {
        #[serde(flatten)]
        keys: Keys,
        to: u32,
    },
    Ease {
        #[serde(flatten)]
        keys: Keys,
        easing: Easing,
    },
    Delete {
        #[serde(flatten)]
        keys: Keys,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewKey {
    frame: u32,
    pose: Option<String>,
    #[serde(default)]
    mirrored: bool,
    #[serde(default)]
    turns: BTreeMap<String, Vec3>,
    #[serde(default)]
    reach: BTreeMap<String, Vec3>,
    shift: Option<Vec3>,
    /// Values of shape keys.
    #[serde(default)]
    shapes: BTreeMap<String, f32>,
    #[serde(default)]
    both_sides: bool,
    easing: Option<Easing>,
}

/// Which keys: all, or only those of some bones, shape keys and frames.
#[derive(Deserialize)]
pub(super) struct Keys {
    bones: Option<Vec<String>>,
    shapes: Option<Vec<String>>,
    from: Option<u32>,
    until: Option<u32>,
}

impl Keys {
    /// Numbers of the bones and shape keys; `None` for all.
    fn tracks(&self, rig: &Rig) -> Result<Option<Vec<BoneId>>, String> {
        if self.bones.is_none() && self.shapes.is_none() {
            return Ok(None);
        }
        let shape = |name: &String| {
            rig.find_shape(name).map(|s| s.id).ok_or_else(|| format!("no clip has keys for the shape key '{name}'"))
        };
        let bones = self.bones.iter().flatten().map(|name| find(rig, name));
        bones.chain(self.shapes.iter().flatten().map(shape)).collect::<Result<_, _>>().map(Some)
    }

    fn find(&self, rig: &Rig, clip: &Clip) -> Result<Vec<KeyId>, String> {
        let tracks = self.tracks(rig)?;
        let frames = self.from.unwrap_or(0)..=self.until.or(self.from).unwrap_or(u32::MAX);
        let is_wanted =
            |&(track, frame): &KeyId| tracks.as_ref().is_none_or(|t| t.contains(&track)) && frames.contains(&frame);
        let found: Vec<_> = clip.keys().filter(is_wanted).collect();
        if found.is_empty() { Err("there are no such keys in the clip".into()) } else { Ok(found) }
    }
}

impl NewKey {
    fn apply(self, rig: &mut Rig, name: &str, clip: &Clip, model: &Model) -> Result<(), String> {
        let frame = self.frame;
        if frame > clip.length {
            return Err(format!("frame {frame} is after the end; set length first"));
        }
        let (posed, bones) = self.pose(rig, clip, &model.space)?;
        if bones.is_empty() && self.shapes.is_empty() {
            return Err("a key needs a pose, turns, a shift, places to reach or shapes".into());
        }
        rig.key_bones(name, frame, &posed, &bones)?;
        let mut tracks = bones;
        for (shape, value) in self.values(model)? {
            tracks.push(rig.key_shape(name, frame, shape, value)?);
        }
        let Some(easing) = self.easing else { return Ok(()) };
        let is_start = clip.loops && frame == clip.length;
        rig.edit_clip(name, |clip| {
            let frames = if is_start { vec![frame, 0] } else { vec![frame] };
            let keys: Vec<_> = frames.iter().flat_map(|&f| tracks.iter().map(move |&t| (t, f))).collect();
            clip.ease(&keys, easing);
            Ok(())
        })
    }

    /// The skeleton in its new pose, and the bones that get a key.
    fn pose(&self, rig: &Rig, clip: &Clip, space: &RigSpace) -> Result<(Rig, Vec<BoneId>), String> {
        let before = rig.at_frame(clip, self.frame as f32);
        let mut posed = before.clone();
        let mut bones: Vec<BoneId> = Vec::new();
        if let Some(pose) = &self.pose {
            posed.apply_pose(pose, self.mirrored)?;
            bones.extend(posed.bones_of(clip));
        }
        for (bone, angles) in &self.turns {
            let [x, y, z] = angles.to_array().map(f32::to_radians);
            let bone = find(rig, bone)?;
            posed.set_turn(bone, Quat::from_euler(EulerRot::YXZ, y, x, z), self.both_sides)?;
            bones.push(bone);
            bones.extend(rig.twin(bone).filter(|_| self.both_sides).map(|b| b.id));
        }
        if let Some(by) = self.shift {
            let first = rig.bones().first().ok_or("this bone does not exist")?.id;
            posed.shift(first, space.to_world.inverse().transform_vector3(by))?;
            bones.push(first);
        }
        for (bone, &to) in &self.reach {
            let bone = find(rig, bone)?;
            posed.pull(bone, space.from_world(to), space.unit, None, self.both_sides)?;
            bones.push(bone);
        }
        bones.extend(before.changed_bones(&posed));
        Ok((posed, bones))
    }

    /// Values of the shape keys, also of those for the other side when both are wanted.
    fn values<'a>(&'a self, model: &'a Model) -> Result<BTreeMap<&'a str, f32>, String> {
        let mut out = BTreeMap::new();
        for (name, &value) in &self.shapes {
            shape_keys::known(model.names(), name)?;
            shape_keys::check_value(name, value)?;
            let other = other_shape(name).filter(|_| self.both_sides);
            let other = other.and_then(|other| model.names().find(|n| *n == other));
            other.into_iter().for_each(|other| _ = out.entry(other).or_insert(value));
        }
        // What is given for a side itself counts more.
        out.extend(self.shapes.iter().map(|(name, &value)| (name.as_str(), value)));
        Ok(out)
    }
}

impl Change {
    pub fn apply(self, rig: &mut Rig, name: &str, model: &Model) -> Result<(), String> {
        let clip = rig.clip(name).ok_or("this clip does not exist")?.clone();
        match self {
            Self::Key(key) => key.apply(rig, name, &clip, model),
            Self::Move { keys, by } => {
                let keys = keys.find(rig, &clip)?;
                rig.edit_clip(name, |clip| {
                    clip.move_keys(&keys, by);
                    Ok(())
                })
            }
            Self::Copy { keys, to } => {
                let copied = clip.copy_keys(&keys.find(rig, &clip)?);
                rig.edit_clip(name, |clip| {
                    clip.paste_keys(&copied, to);
                    Ok(())
                })
            }
            Self::Ease { keys, easing } => {
                let keys = keys.find(rig, &clip)?;
                rig.edit_clip(name, |clip| {
                    clip.ease(&keys, easing);
                    Ok(())
                })
            }
            Self::Delete { keys } => {
                let keys = keys.find(rig, &clip)?;
                rig.edit_clip(name, |clip| {
                    clip.delete_keys(&keys);
                    Ok(())
                })
            }
        }
    }
}
