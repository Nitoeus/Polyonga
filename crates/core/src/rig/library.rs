//! Poses that were saved with a skeleton.

use super::pose::mirrored;
use super::{BoneId, Result, Rig, is_unmoved, is_unturned};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// More would only hide each other in the list.
const MAX_POSES: usize = 200;

/// Turned and moved bones; all others are at rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    turns: Vec<(BoneId, Quat)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shifts: Vec<(BoneId, Vec3)>,
}

impl Pose {
    /// Leaves bones out that another skeleton does not have. The others get their numbers.
    fn with_bones(&self, new: impl Fn(BoneId) -> Option<BoneId>) -> Self {
        let turns = self.turns.iter().filter_map(|&(id, turn)| Some((new(id)?, turn))).collect();
        let shifts = self.shifts.iter().filter_map(|&(id, shift)| Some((new(id)?, shift))).collect();
        Self { name: self.name.clone(), turns, shifts }
    }
}

impl Rig {
    pub fn poses(&self) -> &[Pose] {
        &self.poses
    }

    fn pose_index(&self, name: &str) -> Result<usize> {
        self.poses.iter().position(|p| p.name == name).ok_or_else(|| "this pose does not exist".into())
    }

    /// Remembers the current pose. One with the same name is replaced.
    pub fn save_pose(&mut self, name: &str) -> Result {
        let shown = self.clone();
        self.save_pose_of(name, &shown)
    }

    /// Remembers the pose of another skeleton with the same bones.
    pub fn save_pose_of(&mut self, name: &str, shown: &Rig) -> Result {
        let name = usable(name)?;
        let turned = shown.bones.iter().filter(|b| !is_unturned(&b.turn));
        let moved = shown.bones.iter().filter(|b| !is_unmoved(&b.shift));
        let pose = Pose {
            name: name.clone(),
            turns: turned.map(|b| (b.id, b.turn)).collect(),
            shifts: moved.map(|b| (b.id, b.shift)).collect(),
        };
        match self.pose_index(&name) {
            Ok(i) => self.poses[i] = pose,
            Err(_) if self.poses.len() < MAX_POSES => self.poses.push(pose),
            Err(_) => return Err(format!("a skeleton can keep {MAX_POSES} poses")),
        }
        Ok(())
    }

    /// Takes a saved pose, or what it looks like in a mirror.
    pub fn apply_pose(&mut self, name: &str, is_mirrored: bool) -> Result {
        let pose = self.poses[self.pose_index(name)?].clone();
        self.reset_pose(None);
        for bone in &mut self.bones {
            bone.turn = pose.turns.iter().find(|t| t.0 == bone.id).map_or(bone.turn, |t| t.1);
            bone.shift = pose.shifts.iter().find(|s| s.0 == bone.id).map_or(bone.shift, |s| s.1);
        }
        if is_mirrored {
            self.mirror_pose();
        }
        Ok(())
    }

    /// Lets the left side do what the right side did, and the other way round.
    pub fn mirror_pose(&mut self) {
        let old = self.bones.clone();
        let twins: Vec<_> = old.iter().map(|b| self.twin(b.id).and_then(|t| self.index(t.id))).collect();
        for (i, twin) in twins.into_iter().enumerate() {
            let from = &old[twin.unwrap_or(i)];
            self.bones[i].turn = mirrored(from.turn);
            self.bones[i].shift = from.shift * Vec3::new(-1.0, 1.0, 1.0) + Vec3::ZERO;
        }
    }

    pub fn rename_pose(&mut self, name: &str, new: &str) -> Result {
        let (i, new) = (self.pose_index(name)?, usable(new)?);
        if new != name && self.pose_index(&new).is_ok() {
            return Err("another pose already has this name".into());
        }
        self.poses[i].name = new;
        Ok(())
    }

    pub fn delete_pose(&mut self, name: &str) -> Result {
        self.poses.remove(self.pose_index(name)?);
        Ok(())
    }

    /// Takes over the poses of a skeleton with bones of the same names.
    pub(super) fn take_poses(&mut self, old: &Rig) {
        let new = |id| old.get(id).and_then(|b| self.find(&b.name)).map(|b| b.id);
        self.poses = old.poses.iter().map(|p| p.with_bones(new)).collect();
    }

    /// Forgets bones that are gone.
    pub(super) fn clean_poses(&mut self) {
        let ids: HashSet<BoneId> = self.bones.iter().map(|b| b.id).collect();
        for pose in &mut self.poses {
            *pose = pose.with_bones(|id| ids.contains(&id).then_some(id));
        }
    }

    pub(super) fn validate_poses(&self) -> Result {
        let mut names = HashSet::new();
        for pose in &self.poses {
            let has = |id: BoneId| self.get(id).is_some();
            let is_sound = pose.turns.iter().all(|t| has(t.0) && t.1.is_finite() && t.1.is_normalized())
                && pose.shifts.iter().all(|s| has(s.0) && s.1.is_finite());
            if !is_sound || !names.insert(&pose.name) {
                return Err(format!("the pose '{}' is damaged", pose.name));
            }
        }
        Ok(())
    }
}

fn usable(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() { Err("a pose needs a name".into()) } else { Ok(name.into()) }
}
