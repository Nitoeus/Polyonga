//! What the Animation workspace works on.

use crate::editor::Editor;
use crate::rigging::RigMode;
use crate::timeline::Timeline;
use crate::workspace::Workspace;
use polyonga_core::{Clip, Document, KeyId, ObjectId, Rig, Session};
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

const NO_CLIP: &str = "add a clip first";

pub struct Animating {
    /// Name of the clip that was chosen last. The first one counts without it.
    pub clip: Option<String>,
    /// Only between two frames while the clip plays.
    pub frame: f32,
    pub is_playing: bool,
    /// Moment of the last step while it plays.
    last: Option<f64>,
    /// Poses become keys at once.
    pub is_auto: bool,
    /// Shows the poses of the keys around the current frame.
    pub shows_ghosts: bool,
    /// Selected keys.
    pub keys: Vec<KeyId>,
    pub timeline: Timeline,
    /// Model and clip that the frame and the keys belong to.
    of: Option<(ObjectId, String)>,
    /// Pose that is not a part of the clip yet.
    loose: Option<Moment>,
    shown: Option<Moment>,
}

/// A skeleton in the pose of a frame.
struct Moment {
    rig: Arc<Rig>,
    clip: Arc<Clip>,
    frame: f32,
    pose: Arc<Rig>,
}

impl Moment {
    fn is_of(&self, rig: &Arc<Rig>, clip: &Arc<Clip>, frame: f32) -> bool {
        Arc::ptr_eq(&self.rig, rig) && Arc::ptr_eq(&self.clip, clip) && self.frame == frame
    }
}

impl Default for Animating {
    fn default() -> Self {
        Self {
            clip: None,
            frame: 0.0,
            is_playing: false,
            last: None,
            is_auto: true,
            shows_ghosts: false,
            keys: Vec::new(),
            timeline: Timeline::default(),
            of: None,
            loose: None,
            shown: None,
        }
    }
}

impl Animating {
    pub fn stop(&mut self) {
        (self.is_playing, self.last) = (false, None);
        self.frame = self.frame.round();
    }

    pub fn seek(&mut self, frame: f32) {
        self.stop();
        self.frame = frame.round().max(0.0);
    }

    /// Goes on with the chosen clip under its new name.
    pub fn follow_name(&mut self, name: &str) {
        self.clip = Some(name.to_owned());
        if let Some((_, known)) = &mut self.of {
            name.clone_into(known);
        }
    }

    fn step(&mut self, clip: &Clip, now: f64) {
        let length = clip.length as f32;
        let Some(last) = self.last.replace(now) else {
            // Starts again where nothing would be left to play.
            if self.frame >= length {
                self.frame = 0.0;
            }
            return;
        };
        self.frame += (now - last) as f32 * clip.rate as f32;
        if clip.loops {
            self.frame = self.frame.rem_euclid(length);
        } else if self.frame >= length {
            self.frame = length;
            self.stop();
        }
    }
}

/// Writes values of shape keys into a frame of a clip.
fn key_shapes(doc: &mut Document, root: ObjectId, clip: &str, frame: u32, shapes: &[(String, f32)]) -> Result {
    let names = doc.morph_names(root);
    let own: Vec<f32> = shapes.iter().map(|(name, _)| names.get(name.as_str()).copied().unwrap_or(0.0)).collect();
    doc.edit_rig(root, |rig| {
        let mut values = shapes.iter().zip(own);
        values.try_for_each(|((name, value), own)| rig.key_shape_from(clip, frame, name, *value, own))
    })
}

impl Editor {
    /// Clip that is shown and changed, with its skeleton.
    pub fn chosen_clip(&self, session: &Session) -> Option<(ObjectId, Arc<Rig>, Arc<Clip>)> {
        let (root, rig) = self.rig_target(session)?;
        let chosen = self.animating.clip.as_ref().and_then(|name| rig.clip(name));
        let clip = chosen.or_else(|| rig.clips().first())?.clone();
        Some((root, rig, clip))
    }

    /// What dragging bones does in this workspace.
    pub fn rig_mode(&self) -> RigMode {
        if self.workspace == Workspace::Animate { RigMode::Pose } else { self.rigging.mode }
    }

    /// Skeleton in the pose of the current frame, in the Animation workspace.
    pub fn shown_rig(&self, session: &Session) -> Option<(ObjectId, Arc<Rig>)> {
        if self.workspace != Workspace::Animate {
            return None;
        }
        let (root, rig, clip) = self.chosen_clip(session)?;
        let frame = self.animating.frame;
        let known = [&self.animating.loose, &self.animating.shown].into_iter().flatten();
        let pose = known.into_iter().find(|m| m.is_of(&rig, &clip, frame)).map(|m| m.pose.clone());
        Some((root, pose.unwrap_or_else(|| Arc::new(rig.at_frame(&clip, frame)))))
    }

    /// The same, remembered so that nothing is bent twice.
    pub(crate) fn keep_shown_rig(&mut self, session: &Session) -> Option<(ObjectId, Arc<Rig>)> {
        let (root, pose) = self.shown_rig(session)?;
        let (_, rig, clip) = self.chosen_clip(session)?;
        self.animating.shown = Some(Moment { rig, clip, frame: self.animating.frame, pose: pose.clone() });
        Some((root, pose))
    }

    /// Whether there is a pose that would be lost on another frame.
    pub fn has_loose_pose(&self, session: &Session) -> bool {
        let Some(loose) = &self.animating.loose else { return false };
        self.chosen_clip(session).is_some_and(|(_, rig, clip)| loose.is_of(&rig, &clip, self.animating.frame))
    }

    /// Changes the pose that is shown: that of the project, or the one of the current frame.
    /// `is_whole` writes keys for every bone that takes part, and not only for changed ones.
    pub fn change_pose<T>(
        &mut self,
        session: &mut Session,
        is_whole: bool,
        change: impl FnOnce(&mut Rig) -> Result<T>,
    ) -> Result<T> {
        if self.workspace != Workspace::Animate {
            let (root, _) = self.rig_target(session).ok_or("select a model with a skeleton first")?;
            return session.edit(|doc| doc.edit_rig(root, change));
        }
        self.animating.stop();
        let (root, shown) = self.shown_rig(session).ok_or(NO_CLIP)?;
        let (_, rig, clip) = self.chosen_clip(session).ok_or(NO_CLIP)?;
        let mut pose = Rig::clone(&shown);
        let out = change(&mut pose)?;
        let mut bones = shown.changed_bones(&pose);
        let shapes = shown.changed_shapes(&pose);
        if bones.is_empty() && shapes.is_empty() && !is_whole {
            return Ok(out);
        }
        let frame = self.animating.frame;
        if !self.animating.is_auto {
            self.animating.loose = Some(Moment { rig, clip, frame, pose: Arc::new(pose) });
            return Ok(out);
        }
        if is_whole {
            bones.extend(pose.bones_of(&clip));
        }
        session.edit(|doc| {
            doc.edit_rig(root, |rig| {
                rig.key_start(&clip.name, &shown, &bones)?;
                rig.key_bones(&clip.name, frame as u32, &pose, &bones)
            })?;
            key_shapes(doc, root, &clip.name, frame as u32, &shapes)
        })?;
        Ok(out)
    }

    /// Writes the shown pose into the current frame.
    pub fn add_key(&mut self, session: &mut Session) -> Result {
        self.animating.stop();
        let (root, pose) = self.shown_rig(session).ok_or(NO_CLIP)?;
        let (_, _, clip) = self.chosen_clip(session).ok_or(NO_CLIP)?;
        let mut bones = pose.bones_of(&clip);
        bones.extend(self.rigging.bone);
        // Values that were moved without becoming keys yet.
        let shapes: Vec<(String, f32)> =
            pose.shapes().iter().filter_map(|s| Some((s.name.clone(), s.value?))).collect();
        if bones.is_empty() && shapes.is_empty() {
            bones = pose.bones().iter().map(|b| b.id).collect();
        }
        let frame = self.animating.frame as u32;
        session.edit(|doc| {
            doc.edit_rig(root, |rig| rig.key_bones(&clip.name, frame, &pose, &bones))?;
            key_shapes(doc, root, &clip.name, frame, &shapes)
        })
    }

    /// Changes the chosen clip.
    pub fn edit_clip<T>(&mut self, session: &mut Session, change: impl FnOnce(&mut Clip) -> Result<T>) -> Result<T> {
        let (root, _, clip) = self.chosen_clip(session).ok_or(NO_CLIP)?;
        session.edit(|doc| doc.edit_rig(root, |rig| rig.edit_clip(&clip.name, change)))
    }

    /// Goes on with playing. Returns whether another picture is needed.
    pub(crate) fn sync_clip(&mut self, session: &Session, now: f64) -> bool {
        if self.workspace != Workspace::Animate {
            self.animating.stop();
            return false;
        }
        self.follow_clip(session);
        let Some((_, _, clip)) = self.chosen_clip(session) else { return false };
        if self.animating.is_playing {
            self.animating.step(&clip, now);
        }
        self.animating.is_playing
    }

    /// Forgets what does not fit to the clip any more.
    pub(crate) fn follow_clip(&mut self, session: &Session) {
        let chosen = self.chosen_clip(session);
        let of = chosen.as_ref().map(|(root, _, clip)| (*root, clip.name.clone()));
        let state = &mut self.animating;
        if state.of != of {
            state.seek(0.0);
            state.keys.clear();
            (state.of, state.loose) = (of, None);
        }
        let Some((_, _, clip)) = chosen else {
            state.stop();
            return;
        };
        state.keys.retain(|&(bone, frame)| clip.track(bone).is_some_and(|t| t.key(frame).is_some()));
        state.frame = state.frame.min(clip.length as f32);
    }
}
