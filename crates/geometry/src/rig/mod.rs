//! Skeletons: which bones move which points, bending the surface, and reaching for places.

mod bend;
mod brush;
pub(crate) mod carry;
pub mod fit;
mod reach;
mod shells;
mod skin;
mod solid;
mod weights;

pub use bend::{bend, bend_again};
pub use brush::{WeightBrush, WeightPainter, WeightTarget, WeightTool};
pub use carry::{carry, carry_merged, corners_at};
pub use reach::{Limb, turn_between};
pub use skin::WeightSpot;
pub use solid::Solid;
pub use weights::{Influences, MAX_BONES, Weights};

use glam::{Affine3A, Quat, Vec3};

/// The line of a bone at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub head: Vec3,
    pub tail: Vec3,
}

impl Segment {
    pub fn length(&self) -> f32 {
        self.head.distance(self.tail)
    }

    pub fn at(&self, t: f32) -> Vec3 {
        self.head.lerp(self.tail, t)
    }

    /// Distance of a point to the line between both ends.
    pub fn distance(&self, point: Vec3) -> f32 {
        let along = self.tail - self.head;
        let t = (point - self.head).dot(along) / along.length_squared().max(1e-12);
        self.at(t.clamp(0.0, 1.0)).distance(point)
    }
}

/// Where a bone comes from and how it is turned.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    /// Always earlier in the list than the bone itself.
    pub parent: Option<usize>,
    pub head: Vec3,
    pub turn: Quat,
    pub shift: Vec3,
}

/// How every bone moves away from its rest.
pub fn movements(joints: &[Joint]) -> Vec<Affine3A> {
    let mut out: Vec<Affine3A> = Vec::with_capacity(joints.len());
    for joint in joints {
        let own = Affine3A::from_rotation_translation(joint.turn, joint.head + joint.shift - joint.turn * joint.head);
        out.push(joint.parent.map_or(own, |p| out[p] * own));
    }
    out
}
