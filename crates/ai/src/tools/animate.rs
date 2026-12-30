//! Clips: movements of a skeleton.

use super::clips::{describe, known, list};
use super::rig::find;
use super::schema::{ToolDef, about, flag, id, number, object, one_of, range, steps, text, whole};
use super::{ToolOutput, Toolbox};
use glam::{EulerRot, Quat, Vec3};
use polyonga_core::clip::{Easing, MAX_LENGTH, MAX_RATE};
use polyonga_core::geometry::Bounds;
use polyonga_core::rig::RigSpace;
use polyonga_core::{BoneId, Clip, KeyId, ObjectId, Rig, Stance, Starter};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Frames that decide how much of the surroundings a picture shows.
const MOMENTS: u32 = 8;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animate {
    id: ObjectId,
    clip: String,
    #[serde(default)]
    create: bool,
    copy_of: Option<String>,
    ready: Option<Starter>,
    length: Option<u32>,
    rate: Option<u32>,
    loops: Option<bool>,
    #[serde(default)]
    changes: Vec<Change>,
    #[serde(default)]
    mirror: bool,
    #[serde(default)]
    join: bool,
    rename: Option<String>,
    #[serde(default)]
    delete: bool,
    /// Frame that comes back as a picture.
    show: Option<f32>,
    yaw: Option<f32>,
    pitch: Option<f32>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Key {
        frame: u32,
        pose: Option<String>,
        #[serde(default)]
        mirrored: bool,
        #[serde(default)]
        turns: BTreeMap<String, Vec3>,
        #[serde(default)]
        reach: BTreeMap<String, Vec3>,
        shift: Option<Vec3>,
        #[serde(default)]
        both_sides: bool,
        easing: Option<Easing>,
    },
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

/// Which keys: all, or only those of some bones and frames.
#[derive(Deserialize)]
struct Keys {
    bones: Option<Vec<String>>,
    from: Option<u32>,
    until: Option<u32>,
}

impl Keys {
    fn find(&self, rig: &Rig, clip: &Clip) -> Result<Vec<KeyId>, String> {
        let bones = self.bones.as_ref().map(|names| names.iter().map(|b| find(rig, b)).collect::<Result<Vec<_>, _>>());
        let bones = bones.transpose()?;
        let frames = self.from.unwrap_or(0)..=self.until.or(self.from).unwrap_or(u32::MAX);
        let is_wanted =
            |&(bone, frame): &KeyId| bones.as_ref().is_none_or(|b| b.contains(&bone)) && frames.contains(&frame);
        let found: Vec<_> = clip.keys().filter(is_wanted).collect();
        if found.is_empty() { Err("there are no such keys in the clip".into()) } else { Ok(found) }
    }
}

pub(super) fn definition() -> ToolDef {
    ToolDef::edits(
        "animate",
        "Makes and changes clips, the movements of a model with a skeleton. Read the topic animate first.",
        object(
            json!({
                "id": id(),
                "clip": text(),
                "create": flag(),
                "copy_of": text(),
                "ready": one_of(&["idle", "walk", "run", "jump"]),
                "length": whole(1, MAX_LENGTH),
                "rate": whole(1, MAX_RATE),
                "loops": flag(),
                "changes": about(
                    steps("type", &["key", "move", "copy", "ease", "delete"]),
                    "Such as {\"type\":\"key\",\"frame\":10,\"turns\":{\"head\":[0,30,0]}}.",
                ),
                "mirror": flag(),
                "join": flag(),
                "rename": text(),
                "delete": flag(),
                "show": about(number(), "Frame to picture."),
                "yaw": number(),
                "pitch": range(-90, 90),
            }),
            &["id", "clip"],
        ),
    )
    .more(&["rate", "mirror", "join", "copy_of", "rename", "delete", "yaw", "pitch"])
}

fn change(rig: &mut Rig, name: &str, space: &RigSpace, change: Change) -> Result<(), String> {
    let clip = rig.clip(name).ok_or("this clip does not exist")?.clone();
    match change {
        Change::Key { frame, pose, mirrored, turns, reach, shift, both_sides, easing } => {
            if frame > clip.length {
                return Err(format!("frame {frame} is after the end; set length first"));
            }
            let before = rig.at_frame(&clip, frame as f32);
            let mut posed = before.clone();
            let mut bones: Vec<BoneId> = Vec::new();
            if let Some(pose) = &pose {
                posed.apply_pose(pose, mirrored)?;
                bones.extend(posed.bones_of(&clip));
            }
            for (bone, angles) in &turns {
                let [x, y, z] = angles.to_array().map(f32::to_radians);
                let bone = find(rig, bone)?;
                posed.set_turn(bone, Quat::from_euler(EulerRot::YXZ, y, x, z), both_sides)?;
                bones.push(bone);
                bones.extend(rig.twin(bone).filter(|_| both_sides).map(|b| b.id));
            }
            if let Some(by) = shift {
                let first = rig.bones().first().ok_or("this bone does not exist")?.id;
                posed.shift(first, space.to_world.inverse().transform_vector3(by))?;
                bones.push(first);
            }
            for (bone, &to) in &reach {
                let bone = find(rig, bone)?;
                posed.pull(bone, space.from_world(to), space.unit, None, both_sides)?;
                bones.push(bone);
            }
            bones.extend(before.changed_bones(&posed));
            if bones.is_empty() {
                return Err("a key needs a pose, turns, a shift or places to reach".into());
            }
            rig.key_bones(name, frame, &posed, &bones)?;
            let Some(easing) = easing else { return Ok(()) };
            let is_start = clip.loops && frame == clip.length;
            rig.edit_clip(name, |clip| {
                let frames = if is_start { vec![frame, 0] } else { vec![frame] };
                let keys: Vec<_> = frames.iter().flat_map(|&f| bones.iter().map(move |&b| (b, f))).collect();
                clip.ease(&keys, easing);
                Ok(())
            })
        }
        Change::Move { keys, by } => {
            let keys = keys.find(rig, &clip)?;
            rig.edit_clip(name, |clip| {
                clip.move_keys(&keys, by);
                Ok(())
            })
        }
        Change::Copy { keys, to } => {
            let copied = clip.copy_keys(&keys.find(rig, &clip)?);
            rig.edit_clip(name, |clip| {
                clip.paste_keys(&copied, to);
                Ok(())
            })
        }
        Change::Ease { keys, easing } => {
            let keys = keys.find(rig, &clip)?;
            rig.edit_clip(name, |clip| {
                clip.ease(&keys, easing);
                Ok(())
            })
        }
        Change::Delete { keys } => {
            let keys = keys.find(rig, &clip)?;
            rig.edit_clip(name, |clip| {
                clip.delete_keys(&keys);
                Ok(())
            })
        }
    }
}

impl Toolbox {
    pub(super) fn animate(&mut self, args: Animate) -> Result<ToolOutput, String> {
        let is_change = args.create
            || args.copy_of.is_some()
            || args.ready.is_some()
            || args.mirror
            || args.join
            || args.delete
            || args.rename.is_some()
            || args.length.is_some()
            || args.rate.is_some()
            || args.loops.is_some()
            || !args.changes.is_empty();
        let mut name = args.clip.trim().to_owned();
        if is_change {
            self.edit(|doc| {
                let root = doc.rig_of(args.id).ok_or("this object has no skeleton; fit a template first")?.0;
                let space = doc.rig_space(root);
                doc.edit_rig(root, |rig| {
                    match (&args.copy_of, args.ready) {
                        (Some(_), Some(_)) => return Err("a new clip is either a copy or a ready one".into()),
                        (Some(old), None) => rig.copy_clip(old, &name)?,
                        (None, Some(ready)) => rig.add_starter(ready, &name, space.unit)?,
                        (None, None) if args.create => rig.add_clip(&name)?,
                        (None, None) => known(rig, &name)?,
                    }
                    if args.delete {
                        return rig.delete_clip(&name);
                    }
                    rig.edit_clip(&name, |clip| {
                        clip.length = args.length.unwrap_or(clip.length);
                        clip.rate = args.rate.unwrap_or(clip.rate);
                        clip.loops = args.loops.unwrap_or(clip.loops);
                        Ok(())
                    })?;
                    args.changes.into_iter().try_for_each(|c| change(rig, &name, &space, c))?;
                    if args.join {
                        rig.edit_clip(&name, |clip| {
                            clip.join();
                            Ok(())
                        })?;
                    }
                    if args.mirror {
                        rig.mirror_clip(&name)?;
                    }
                    if let Some(new) = &args.rename {
                        rig.rename_clip(&name, new)?;
                        new.trim().clone_into(&mut name);
                    }
                    Ok(())
                })
            })?;
        }
        let doc = self.session.lock().doc().clone();
        let (root, rig) = doc.rig_of(args.id).ok_or("this object has no skeleton; fit a template first")?;
        if args.delete {
            return Ok(ToolOutput::json(json!({ "clips": list(rig) })));
        }
        known(rig, &name)?;
        let clip = rig.clip(&name).ok_or("this clip does not exist")?;
        let mut out = ToolOutput::json(json!({ "clip": describe(rig, clip), "clips": list(rig) }));
        if let Some(frame) = args.show {
            if !(0.0..=clip.length as f32).contains(&frame) {
                return Err(format!("show has to be between 0 and {}, the length of the clip", clip.length));
            }
            let parts = doc.subtree(root);
            let mut model = |frame: f32| {
                let pose = Arc::new(rig.at_frame(clip, frame));
                let stance = |id| if id == root { Stance::As(pose.clone()) } else { Stance::Own };
                let mut instances = self.evaluator.scene_with(&doc, stance);
                instances.retain(|i| !i.is_operand && parts.contains(&i.id));
                instances
            };
            // The same view for every frame, so that pictures can be compared.
            let length = clip.length as f32;
            let views = (0..MOMENTS).map(|i| length * i as f32 / MOMENTS as f32);
            let area = views.flat_map(&mut model).fold(Bounds::EMPTY, |area, i| area.union(i.bounds()));
            let instances = model(frame);
            out.png =
                Some(self.preview(&instances, Some(area), &doc.palette, args.yaw, args.pitch, Default::default())?);
        }
        Ok(out)
    }
}
