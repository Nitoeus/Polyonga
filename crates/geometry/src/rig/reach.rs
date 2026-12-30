//! Two bones that bring their end to a place, like an arm or a leg.

use glam::{Mat3, Quat, Vec3};

/// Below this part of its length, a limb counts as straight.
const STRAIGHT: f32 = 0.02;

/// Places of an arm or a leg and the way its middle bends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb {
    pub root: Vec3,
    pub middle: Vec3,
    pub end: Vec3,
    /// Direction from the straight line to the middle, across the limb.
    pub bend: Vec3,
}

impl Limb {
    /// `hint` tells the way of the middle while the limb is straight.
    pub fn new([root, middle, end]: [Vec3; 3], hint: Vec3) -> Self {
        let along = (end - root).try_normalize().or((middle - root).try_normalize()).unwrap_or(Vec3::NEG_Y);
        let off = (middle - root).reject_from_normalized(along);
        let is_bent = off.length() > STRAIGHT * (root.distance(middle) + middle.distance(end));
        Self { root, middle, end, bend: across(if is_bent { off } else { hint }, along) }
    }

    fn along(&self) -> Vec3 {
        (self.end - self.root).try_normalize().or((self.middle - self.root).try_normalize()).unwrap_or(Vec3::NEG_Y)
    }

    /// Brings the end to a place, or as close as the bones allow. Small steps never flip
    /// the middle over.
    pub fn reach(&self, target: Vec3) -> Self {
        let (upper, lower) = (self.root.distance(self.middle), self.middle.distance(self.end));
        let before = self.along();
        let way = target - self.root;
        // Right at the root there is no direction, so it stays the same.
        let along = if way.length() > (upper + lower) * 1e-3 { way.normalize() } else { before };
        let bend = across(Quat::from_rotation_arc(before, along) * self.bend, along);
        let length = way.length().clamp((upper - lower).abs(), upper + lower);
        let forward = if length > 1e-6 {
            ((upper * upper + length * length - lower * lower) / (2.0 * length)).clamp(-upper, upper)
        } else {
            0.0
        };
        let aside = (upper * upper - forward * forward).max(0.0).sqrt();
        let middle = self.root + along * forward + bend * aside;
        Self { root: self.root, middle, end: self.root + along * length, bend }
    }

    /// Rotations of both bones from one state of the limb to another.
    pub fn turns(&self, to: &Self) -> [Quat; 2] {
        let normal = |limb: &Self| limb.along().cross(limb.bend);
        let turn = |a: Vec3, b: Vec3| frame(b, normal(to)) * frame(a, normal(self)).inverse();
        [turn(self.middle - self.root, to.middle - to.root), turn(self.end - self.middle, to.end - to.middle)]
    }
}

/// Part of a direction that is at right angles to another one.
fn across(direction: Vec3, along: Vec3) -> Vec3 {
    direction.reject_from_normalized(along).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector())
}

fn frame(along: Vec3, normal: Vec3) -> Quat {
    let x = along.try_normalize().unwrap_or(Vec3::X);
    let y = across(normal, x);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// Shortest rotation from one direction to another.
pub fn turn_between(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}
