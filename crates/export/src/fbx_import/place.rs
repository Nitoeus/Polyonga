//! Places of objects. FBX turns and scales around points of their own, with more rotations
//! before and after the one that people see.

use super::scene::Object;
use glam::{DMat4, DQuat, DVec3};

/// Place, rotation and size in the parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub shift: DVec3,
    pub turn: DQuat,
    pub size: DVec3,
}

impl Spot {
    pub fn matrix(&self) -> DMat4 {
        DMat4::from_scale_rotation_translation(self.size, self.turn, self.shift)
    }

    pub fn is_near(&self, other: &Self) -> bool {
        let far = self.shift.abs().max_element().max(1.0);
        self.shift.distance(other.shift) < far * 1e-4
            && self.size.distance(other.size) < 1e-4
            && self.turn.dot(other.turn).abs() > 1.0 - 1e-7
    }
}

/// Settings of an object that say where it is.
pub struct Joint {
    pub shift: DVec3,
    /// Angles in degrees.
    pub turn: DVec3,
    pub size: DVec3,
    order: i64,
    before: DQuat,
    after: DQuat,
    turn_offset: DVec3,
    turn_pivot: DVec3,
    size_offset: DVec3,
    size_pivot: DVec3,
    /// Whether the size of the parent does not count, and what takes it back then.
    ignores_parent: bool,
    back: DVec3,
}

fn turned(angles: DVec3, order: i64) -> DQuat {
    let DVec3 { x, y, z } = angles.map(f64::to_radians);
    let (x, y, z) = (DQuat::from_rotation_x(x), DQuat::from_rotation_y(y), DQuat::from_rotation_z(z));
    // The first letter is turned first, so it stands last.
    match order {
        1 => y * z * x,
        2 => x * z * y,
        3 => z * x * y,
        4 => y * x * z,
        5 => x * y * z,
        _ => z * y * x,
    }
}

impl Joint {
    pub fn new(object: &Object) -> Self {
        let vector = |name: &str| object.vector(name).unwrap_or_default();
        // Only then do the rotations before and after count.
        let is_active = object.whole("RotationActive").is_some_and(|on| on != 0);
        let extra = |name: &str| if is_active { turned(vector(name), 0) } else { DQuat::IDENTITY };
        Self {
            shift: vector("Lcl Translation"),
            turn: vector("Lcl Rotation"),
            size: object.vector("Lcl Scaling").unwrap_or(DVec3::ONE),
            order: object.whole("RotationOrder").filter(|_| is_active).unwrap_or_default(),
            before: extra("PreRotation"),
            after: extra("PostRotation").inverse(),
            turn_offset: vector("RotationOffset"),
            turn_pivot: vector("RotationPivot"),
            size_offset: vector("ScalingOffset"),
            size_pivot: vector("ScalingPivot"),
            ignores_parent: object.whole("InheritType") == Some(2),
            back: DVec3::ONE,
        }
    }

    /// Takes the size of the parent back for objects that do not want it.
    pub fn undo(&mut self, parent: Option<DVec3>) {
        let usable = parent.filter(|s| self.ignores_parent && s.abs().min_element() > 1e-9);
        self.back = usable.map_or(DVec3::ONE, DVec3::recip);
    }

    pub fn rest(&self) -> Spot {
        self.at(self.shift, self.turned(self.turn), self.size)
    }

    /// The rotation of angles in degrees.
    pub fn turned(&self, angles: DVec3) -> DQuat {
        turned(angles, self.order)
    }

    /// Place with other values, such as at a moment of a clip.
    pub fn at(&self, shift: DVec3, turn: DQuat, size: DVec3) -> Spot {
        let turn = (self.before * turn * self.after).normalize();
        let inner = self.size_offset + self.size_pivot - size * self.size_pivot - self.turn_pivot;
        Spot { shift: shift + self.turn_offset + self.turn_pivot + turn * inner, turn, size: size * self.back }
    }
}

/// Moves the points of a shape, but nothing that stands on it.
pub fn own_place(object: &Object) -> DMat4 {
    let vector = |name: &str| object.vector(name);
    DMat4::from_scale_rotation_translation(
        vector("GeometricScaling").unwrap_or(DVec3::ONE),
        turned(vector("GeometricRotation").unwrap_or_default(), 0),
        vector("GeometricTranslation").unwrap_or_default(),
    )
}

/// How the axes of the file turn into ours, where y is up and the front looks to +z.
pub fn axes(settings: &Object) -> DQuat {
    let axis = |name: &str, usual: i64| {
        let which = settings.whole(&format!("{name}Axis")).filter(|a| (0..3).contains(a)).unwrap_or(usual);
        let is_back = settings.whole(&format!("{name}AxisSign")).is_some_and(|s| s < 0);
        DVec3::AXES[which as usize] * if is_back { -1.0 } else { 1.0 }
    };
    let (up, front) = (axis("Up", 1), axis("Front", 2));
    if up.dot(front) != 0.0 {
        return DQuat::IDENTITY;
    }
    // Files that look like in a mirror are turned as well as possible.
    DQuat::from_mat3(&glam::DMat3::from_cols(up.cross(front), up, front).transpose()).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_those_of_all_steps_in_a_row() {
        let v = DVec3::new;
        for order in 0..6 {
            let (before, after) = (turned(v(-90.0, 10.0, 5.0), 0), turned(v(20.0, 0.0, 30.0), 0).inverse());
            let joint = Joint {
                shift: v(1.0, 2.0, 3.0),
                turn: v(10.0, 20.0, 30.0),
                size: v(2.0, 1.0, 0.5),
                order,
                before,
                after,
                turn_offset: v(0.1, 0.2, 0.3),
                turn_pivot: v(1.0, 0.0, 0.5),
                size_offset: v(0.0, 0.4, 0.0),
                size_pivot: v(0.3, 0.3, 0.9),
                ignores_parent: false,
                back: DVec3::ONE,
            };
            let shift = DMat4::from_translation;
            let turn = DMat4::from_quat;
            let wanted = shift(joint.shift)
                * shift(joint.turn_offset)
                * shift(joint.turn_pivot)
                * turn(before)
                * turn(turned(joint.turn, order))
                * turn(after)
                * shift(-joint.turn_pivot)
                * shift(joint.size_offset)
                * shift(joint.size_pivot)
                * DMat4::from_scale(joint.size)
                * shift(-joint.size_pivot);
            assert!(joint.rest().matrix().abs_diff_eq(wanted, 1e-9), "{order}");
        }
        // Around x first, then y, then z.
        let turned = turned(v(90.0, 0.0, 90.0), 0) * DVec3::Y;
        assert!(turned.distance(DVec3::Z) < 1e-9, "{turned}");
    }
}
