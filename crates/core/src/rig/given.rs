//! Skeletons that were made by other programs.

use super::{Bone, HandWeights, Result, Rig, SIDES, other_side};
use crate::document::Document;
use crate::eval::Evaluated;
use crate::object::ObjectId;
use glam::{Quat, Vec3};
use polyonga_geometry::rig::Weights;
use std::sync::Arc;

impl Rig {
    /// A skeleton at rest. Bones without a name, or with one that is taken, get another.
    pub fn given(bones: Vec<Bone>) -> Result<Self> {
        let mut out = Self::default();
        for mut bone in bones {
            let name = bone.name.trim();
            bone.name = out.free_name(if name.is_empty() { "bone" } else { name });
            out.bones.push(bone);
        }
        let left = out.bones.iter().filter(|b| b.name.starts_with(SIDES[0]));
        let pairs = left.filter_map(|b| Some(b.head.x + out.find(&other_side(&b.name)?)?.head.x));
        let pairs: Vec<f32> = pairs.collect();
        if !pairs.is_empty() {
            out.middle = pairs.iter().sum::<f32>() / pairs.len() as f32 / 2.0;
        }
        out.validate()?;
        Ok(out)
    }

    /// Sets the rotation and the distance from the rest of every bone.
    pub fn set_pose(&mut self, pose: &[(Quat, Vec3)]) {
        for (bone, &(turn, shift)) in self.bones.iter_mut().zip(pose) {
            (bone.turn, bone.shift) = (turn, shift);
        }
    }
}

impl Document {
    /// Ties the points of an object to bones, by the places of the bones in the skeleton.
    pub fn set_weights(&mut self, id: ObjectId, weights: &Weights) -> Result {
        let object = self.require(id)?;
        let (_, rig) = self.rig_of(id).ok_or("this object has no skeleton")?;
        let mesh = Evaluated::base(object).mesh;
        let is_known = |&(bone, _): &(u16, f32)| usize::from(bone) < rig.bones.len();
        if weights.0.len() != mesh.positions.len() || !weights.0.iter().flatten().all(is_known) {
            return Err("the weights do not fit to the object".into());
        }
        let first = weights.0.first().map_or(0, |w| w[0].0);
        // One bone alone is easier to change later than the same weight everywhere.
        let is_rigid = weights.0.iter().all(|w| w[0].0 == first && w[0].1 > 0.9999);
        let follows = is_rigid.then(|| rig.bones[usize::from(first)].id);
        let painted = follows.is_none().then(|| Arc::new(HandWeights::new(&mesh, weights, rig, None)));
        let object = self.get_mut(id)?;
        (object.follows, object.weights) = (follows, painted);
        Ok(())
    }
}
