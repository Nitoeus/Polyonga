//! Clips: movements of a skeleton.

use super::clip_keys::{Change, Model};
use super::clips::{describe, known, list};
use super::schema::{ToolDef, about, flag, id, number, object, one_of, range, steps, text, whole};
use super::{ToolOutput, Toolbox};
use polyonga_core::clip::{MAX_LENGTH, MAX_RATE};
use polyonga_core::geometry::Bounds;
use polyonga_core::{Document, ObjectId, Stance, Starter};
use serde::Deserialize;
use serde_json::json;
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
    .more(&[
        "ready", "length", "loops", "show", "rate", "mirror", "join", "copy_of", "rename", "delete", "yaw", "pitch",
    ])
}

/// Shape keys alone need a skeleton as well, because it holds the clips.
fn no_skeleton(doc: &Document, id: ObjectId) -> String {
    let has_keys = !doc.morph_names(id).is_empty();
    let text = if has_keys {
        "this object has no skeleton, which holds the clips; add one with the rig tool, where fit chain and count 1 are enough for shape keys"
    } else {
        "this object has no skeleton; fit a template first"
    };
    text.into()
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
                let root = doc.rig_of(args.id).ok_or_else(|| no_skeleton(doc, args.id))?.0;
                let model = Model::new(doc, root);
                doc.edit_rig(root, |rig| {
                    match (&args.copy_of, args.ready) {
                        (Some(_), Some(_)) => return Err("a new clip is either a copy or a ready one".into()),
                        (Some(old), None) => rig.copy_clip(old, &name)?,
                        (None, Some(ready)) => rig.add_starter(ready, &name, model.space.unit)?,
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
                    args.changes.into_iter().try_for_each(|c| c.apply(rig, &name, &model))?;
                    if args.join {
                        rig.edit_clip(&name, |clip| {
                            clip.join();
                            Ok(())
                        })?;
                    }
                    if args.mirror {
                        rig.mirror_clip(&name, &model.shape_keys)?;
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
        let (root, rig) = doc.rig_of(args.id).ok_or_else(|| no_skeleton(&doc, args.id))?;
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
