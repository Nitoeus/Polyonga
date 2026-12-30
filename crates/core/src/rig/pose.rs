//! Turning bones. All places are in meters, in the directions of the skeleton.

use super::{BoneId, Result, Rig};
use glam::{Quat, Vec3};
use polyonga_geometry::rig::{Limb, turn_between};

/// What dragging the end of a bone does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    /// Its parent bends along, so that the end arrives.
    Reach,
    /// The bone only points there.
    Aim,
}

pub(crate) fn mirrored(turn: Quat) -> Quat {
    Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w)
}

impl Rig {
    pub fn pull_of(&self, id: BoneId) -> Pull {
        let has_both = self.get(id).is_some_and(|b| b.bend.is_some() && b.parent.is_some());
        if has_both { Pull::Reach } else { Pull::Aim }
    }

    /// Sets the rotation of a bone against its parent, and that of its twin.
    pub fn set_turn(&mut self, id: BoneId, turn: Quat, is_mirrored: bool) -> Result {
        let i = self.require(id)?;
        if !turn.is_finite() || turn.length_squared() < 1e-6 {
            return Err("a rotation needs finite numbers".into());
        }
        // Undoing a rotation by hand should be the rest again, not almost the rest.
        let clean = |turn: Quat| {
            let turn = turn.normalize();
            if turn.is_near_identity() { Quat::IDENTITY } else { turn }
        };
        self.bones[i].turn = clean(turn);
        if is_mirrored && let Some(twin) = self.twin(id).map(|t| t.id) {
            let i = self.require(twin)?;
            self.bones[i].turn = clean(mirrored(turn));
        }
        Ok(())
    }

    fn rotations(&self) -> Vec<Quat> {
        let mut out: Vec<Quat> = Vec::with_capacity(self.bones.len());
        for (i, bone) in self.bones.iter().enumerate() {
            out.push(self.parent_index(i).map_or(bone.turn, |p| out[p] * bone.turn));
        }
        out
    }

    /// Turns a bone further, as seen from outside.
    pub fn rotate(&mut self, id: BoneId, change: Quat, is_mirrored: bool) -> Result {
        let i = self.require(id)?;
        let parent = self.parent_index(i).map_or(Quat::IDENTITY, |p| self.rotations()[p]);
        self.set_turn(id, parent.inverse() * change * parent * self.bones[i].turn, is_mirrored)
    }

    /// Moves a bone without a parent, and the whole model with it.
    pub fn shift(&mut self, id: BoneId, shift: Vec3) -> Result {
        let i = self.require(id)?;
        if self.bones[i].parent.is_some() || !shift.is_finite() {
            return Err("only the first bone can be moved in a pose".into());
        }
        self.bones[i].shift = shift;
        Ok(())
    }

    /// Brings the end of a bone to a place. `bend` is the result of the step before while
    /// dragging, so that knees and elbows never flip over.
    pub fn pull(
        &mut self,
        id: BoneId,
        target: Vec3,
        unit: Vec3,
        bend: Option<Vec3>,
        is_mirrored: bool,
    ) -> Result<Vec3> {
        let low = self.require(id)?;
        if !target.is_finite() {
            return Err("a target needs three finite numbers".into());
        }
        let posed = self.posed(unit);
        let up = self.parent_index(low).zip(self.bones[low].bend);
        let Some((up, hint)) = up else {
            let turn = turn_between(posed[low].tail - posed[low].head, target - posed[low].head);
            self.rotate(id, turn, is_mirrored)?;
            return Ok(Vec3::ZERO);
        };
        let turns = self.rotations();
        let places = [posed[up].head, posed[low].head, posed[low].tail];
        let mut limb = Limb::new(places, turns[up] * hint);
        if let Some(bend) = bend.filter(|b| b.is_normalized()) {
            limb.bend = bend;
        }
        let reached = limb.reach(target);
        let [turn_up, turn_low] = limb.turns(&reached);
        let (new_up, new_low) = (turn_up * turns[up], turn_low * turns[low]);
        let above = self.parent_index(up).map_or(Quat::IDENTITY, |p| turns[p]);
        // Hands and feet keep their direction.
        let tips: Vec<_> = self.children(id).filter_map(|c| Some((c.id, turns[self.index(c.id)?]))).collect();
        self.set_turn(self.bones[up].id, above.inverse() * new_up, is_mirrored)?;
        self.set_turn(id, new_up.inverse() * new_low, is_mirrored)?;
        for (tip, turn) in tips {
            self.set_turn(tip, new_low.inverse() * turn, is_mirrored)?;
        }
        Ok(reached.bend)
    }

    /// Brings one bone, or all of them, back to their rest.
    pub fn reset_pose(&mut self, only: Option<BoneId>) {
        for bone in self.bones.iter_mut().filter(|b| only.is_none_or(|id| b.id == id)) {
            (bone.turn, bone.shift) = (Quat::IDENTITY, Vec3::ZERO);
        }
    }
}
