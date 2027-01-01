//! Clips as a part of their skeleton.

use super::{Clip, Key, MAX_CLIPS, Result};
use crate::rig::{BoneId, Rig, mirrored, other_shape, shape_key};
use glam::{Quat, Vec3};
use std::collections::HashSet;
use std::sync::Arc;

impl Rig {
    pub fn clips(&self) -> &[Arc<Clip>] {
        &self.clips
    }

    pub fn clip(&self, name: &str) -> Option<&Arc<Clip>> {
        self.clips.iter().find(|c| c.name == name)
    }

    fn clip_index(&self, name: &str) -> Result<usize> {
        self.clips.iter().position(|c| c.name == name).ok_or_else(|| "this clip does not exist".into())
    }

    fn free_clip_name(&self, name: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a clip needs a name".into());
        }
        if self.clip(name).is_some() {
            return Err("another clip already has this name".into());
        }
        Ok(name.into())
    }

    fn insert_clip(&mut self, clip: Clip, at: usize) -> Result {
        if self.clips.len() >= MAX_CLIPS {
            return Err(format!("a skeleton can keep {MAX_CLIPS} clips"));
        }
        self.clips.insert(at, Arc::new(clip));
        Ok(())
    }

    /// Starts a clip with the current pose as its first key.
    pub fn add_clip(&mut self, name: &str) -> Result {
        let mut clip = Clip::new(&self.free_clip_name(name)?);
        for bone in self.bones.iter().filter(|b| b.turn != Quat::IDENTITY || b.shift != Vec3::ZERO) {
            clip.put(bone.id, Key { frame: 0, turn: bone.turn, shift: bone.shift, easing: Default::default() });
        }
        self.insert_clip(clip, self.clips.len())
    }

    /// Copies a clip and puts the copy behind it.
    pub fn copy_clip(&mut self, name: &str, new: &str) -> Result {
        let (i, name) = (self.clip_index(name)?, self.free_clip_name(new)?);
        self.insert_clip(Clip { name, ..Clip::clone(&self.clips[i]) }, i + 1)
    }

    pub fn rename_clip(&mut self, name: &str, new: &str) -> Result {
        let i = self.clip_index(name)?;
        if new.trim() != name {
            let new = self.free_clip_name(new)?;
            Arc::make_mut(&mut self.clips[i]).name = new;
        }
        Ok(())
    }

    pub fn delete_clip(&mut self, name: &str) -> Result {
        self.clips.remove(self.clip_index(name)?);
        Ok(())
    }

    /// Lets one shape key do what another one does, in clips where it does nothing yet.
    pub(crate) fn copy_tracks(&mut self, from: BoneId, to: BoneId) {
        for clip in &mut self.clips {
            if let Some(mut track) = clip.track(from).filter(|_| clip.track(to).is_none()).cloned() {
                track.bone = to;
                Arc::make_mut(clip).tracks.push(track);
            }
        }
    }

    /// Lets the left side do what the right side did, and the other way round. `shapes` are the
    /// names of all shape keys of the model, which may not be in any clip yet.
    pub fn mirror_clip(&mut self, name: &str, shapes: &[String]) -> Result {
        let i = self.clip_index(name)?;
        let others = self.clips[i].tracks.iter().filter_map(|t| other_shape(&self.shape(t.bone)?.name));
        for other in others.filter(|other| shapes.contains(other)).collect::<Vec<_>>() {
            self.shape_id(&other)?;
        }
        let mut clip = Clip::clone(&self.clips[i]);
        for track in &mut clip.tracks {
            if self.shape(track.bone).is_some() {
                track.bone = self.shape_twin(track.bone).unwrap_or(track.bone);
                continue;
            }
            track.bone = self.twin(track.bone).map_or(track.bone, |twin| twin.id);
            track.change(|key| {
                key.turn = mirrored(key.turn);
                key.shift = key.shift * Vec3::new(-1.0, 1.0, 1.0) + Vec3::ZERO;
            });
        }
        self.clips[i] = Arc::new(clip);
        Ok(())
    }

    /// Changes everything of a clip but its name.
    pub fn edit_clip<T>(&mut self, name: &str, change: impl FnOnce(&mut Clip) -> Result<T>) -> Result<T> {
        let i = self.clip_index(name)?;
        change(Arc::make_mut(&mut self.clips[i]))
    }

    /// The skeleton in the pose of a moment of a clip.
    pub fn at_frame(&self, clip: &Clip, frame: f32) -> Self {
        let mut out = self.clone();
        out.reset_pose(None);
        for track in clip.tracks() {
            if let Some(bone) = out.bones.iter_mut().find(|b| b.id == track.bone) {
                (bone.turn, bone.shift) = track.at(frame, clip.length, clip.loops);
            }
        }
        out.take_values(clip, frame);
        out
    }

    /// Writes the pose of some bones and shape keys into a clip.
    pub fn key_bones(&mut self, name: &str, frame: u32, pose: &Rig, bones: &[BoneId]) -> Result {
        let posed = pose.bones.iter().filter(|b| bones.contains(&b.id));
        let posed = posed.map(|b| (b.id, Key { frame, turn: b.turn, shift: b.shift, easing: Default::default() }));
        let shaped = pose.shapes().iter().filter(|s| bones.contains(&s.id) && self.shape(s.id).is_some());
        let shaped = shaped.filter_map(|s| Some((s.id, shape_key(frame, s.value?))));
        let keys: Vec<_> = posed.chain(shaped).collect();
        self.edit_clip(name, |clip| {
            keys.into_iter().for_each(|(id, key)| clip.put_at(id, key));
            Ok(())
        })
    }

    /// Keeps the pose before a change at the start of a clip, for bones that get their first
    /// key later. Otherwise they would have the new pose from the start.
    pub fn key_start(&mut self, name: &str, before: &Rig, bones: &[BoneId]) -> Result {
        let clip = &self.clips[self.clip_index(name)?];
        let new: Vec<BoneId> = bones.iter().copied().filter(|&b| clip.track(b).is_none()).collect();
        self.key_bones(name, 0, before, &new)
    }

    /// Bones that have another place in another pose.
    pub fn changed_bones(&self, other: &Rig) -> Vec<BoneId> {
        let is_changed = |(a, b): &(&crate::rig::Bone, &crate::rig::Bone)| (a.turn, a.shift) != (b.turn, b.shift);
        self.bones.iter().zip(&other.bones).filter(is_changed).map(|(b, _)| b.id).collect()
    }

    /// Bones that a whole pose needs in a clip: those with keys, and those that are not at rest.
    pub fn bones_of(&self, clip: &Clip) -> Vec<BoneId> {
        let is_used =
            |b: &&crate::rig::Bone| clip.track(b.id).is_some() || b.turn != Quat::IDENTITY || b.shift != Vec3::ZERO;
        let shapes = self.shapes().iter().map(|s| s.id).filter(|&id| clip.track(id).is_some());
        self.bones.iter().filter(is_used).map(|b| b.id).chain(shapes).collect()
    }

    /// Takes over the clips of a skeleton with bones of the same names.
    pub(crate) fn take_clips(&mut self, old: &Rig) {
        let bone = |id| old.get(id).and_then(|b| self.find(&b.name)).map(|b| b.id);
        let new = |id| bone(id).or_else(|| old.shape(id).map(|s| s.id));
        let with_bones = |clip: &Arc<Clip>| {
            let mut clip = Clip::clone(clip);
            clip.tracks.retain_mut(|t| new(t.bone).map(|id| t.bone = id).is_some());
            Arc::new(clip)
        };
        self.clips = old.clips.iter().map(with_bones).collect();
        self.shapes = old.shapes.clone();
    }

    /// Forgets bones that are gone.
    pub(crate) fn clean_clips(&mut self) {
        let bones = self.bones.iter().map(|b| b.id);
        let ids: HashSet<BoneId> = bones.chain(self.shapes().iter().map(|s| s.id)).collect();
        for clip in &mut self.clips {
            if clip.tracks.iter().any(|t| !ids.contains(&t.bone)) {
                Arc::make_mut(clip).tracks.retain(|t| ids.contains(&t.bone));
            }
        }
        self.clean_shapes();
    }

    pub(crate) fn validate_clips(&self) -> Result {
        let mut names = HashSet::new();
        for clip in &self.clips {
            clip.validate(self)?;
            if clip.name.trim().is_empty() || !names.insert(&clip.name) {
                return Err(format!("the clip '{}' is damaged", clip.name));
            }
        }
        Ok(())
    }
}
