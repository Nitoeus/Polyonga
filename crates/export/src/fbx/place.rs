//! Places as FBX knows them: in centimeters, turned around x, then y, then z.

use glam::{DMat3, DMat4, DQuat, DVec3, EulerRot, Mat4, Quat, Vec3};

/// Centimeters in a meter. Files with another unit get a wrong size in some programs.
pub(super) const CENTIMETERS: f64 = 100.0;

#[derive(Clone, Copy)]
pub(super) struct Place {
    pub shift: DVec3,
    pub turn: DQuat,
    pub scale: DVec3,
}

impl Place {
    pub fn new(shift: Vec3, turn: Quat, scale: Vec3) -> Self {
        // Dividing by its own length leaves a size of almost one.
        let scale = if scale.abs_diff_eq(Vec3::ONE, 1e-5) { Vec3::ONE } else { scale };
        Self { shift: shift.as_dvec3(), turn: turn.as_dquat().normalize(), scale: scale.as_dvec3() }
    }

    /// Skewed places need two objects inside of each other: every matrix turns, scales and
    /// turns again.
    pub fn split(at: Mat4) -> (Self, Option<Self>) {
        let (scale, turn, shift) = at.to_scale_rotation_translation();
        let plain = Self::new(shift, turn, scale);
        if plain.matrix().as_mat4().abs_diff_eq(at, 1e-4 * scale.abs().max_element().max(1.0)) {
            return (plain, None);
        }
        let at = at.as_dmat4();
        let shape = DMat3::from_mat4(at);
        let inner = main_axes(shape.transpose() * shape);
        let stretched = shape * inner;
        let mut scale = DVec3::from_array(std::array::from_fn(|i| stretched.col(i).length()));
        if shape.determinant() < 0.0 {
            scale.x = -scale.x;
        }
        let outer =
            DMat3::from_cols(stretched.x_axis / scale.x, stretched.y_axis / scale.y, stretched.z_axis / scale.z);
        let inner = DQuat::from_mat3(&inner.transpose());
        (
            Self { shift: at.w_axis.truncate(), turn: DQuat::from_mat3(&outer), scale },
            Some(Self { shift: DVec3::ZERO, turn: inner, scale: DVec3::ONE }),
        )
    }

    pub fn matrix(&self) -> DMat4 {
        DMat4::from_scale_rotation_translation(self.scale, self.turn, self.shift)
    }
}

/// The rotation that makes a symmetric matrix diagonal.
fn main_axes(mut matrix: DMat3) -> DMat3 {
    let mut axes = DMat3::IDENTITY;
    for _ in 0..12 {
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            let off = matrix.col(b)[a];
            if off.abs() < 1e-14 {
                continue;
            }
            let angle = 0.5 * (2.0 * off).atan2(matrix.col(b)[b] - matrix.col(a)[a]);
            let (sin, cos) = angle.sin_cos();
            let mut turn = DMat3::IDENTITY;
            turn.col_mut(a)[a] = cos;
            turn.col_mut(b)[b] = cos;
            turn.col_mut(b)[a] = sin;
            turn.col_mut(a)[b] = -sin;
            matrix = turn.transpose() * matrix * turn;
            axes *= turn;
        }
    }
    axes
}

/// Angles in degrees.
pub(super) fn angles(turn: DQuat) -> DVec3 {
    let (z, y, x) = turn.to_euler(EulerRot::ZYX);
    DVec3::new(x, y, z).map(f64::to_degrees)
}

pub(super) fn from_angles(angles: DVec3) -> DQuat {
    let DVec3 { x, y, z } = angles.map(f64::to_radians);
    DQuat::from_euler(EulerRot::ZYX, z, y, x)
}

/// The way to write the same rotation that is closest to the angles before it.
pub(super) fn angles_near(turn: DQuat, before: DVec3) -> DVec3 {
    let one = angles(turn);
    let other = DVec3::new(one.x + 180.0, 180.0 - one.y, one.z + 180.0);
    let [one, other] = [one, other].map(|a| a - ((a - before) / 360.0).round() * 360.0);
    if one.distance_squared(before) <= other.distance_squared(before) { one } else { other }
}

/// A matrix the way files store it, with its place in centimeters.
pub(super) fn numbers(at: DMat4) -> Vec<f64> {
    let mut at = at;
    at.w_axis = (at.w_axis.truncate() * CENTIMETERS).extend(1.0);
    at.to_cols_array().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skewed_places_are_split() {
        let one = |scale, angle: f32| Mat4::from_scale(scale) * Mat4::from_rotation_y(angle);
        for scale in [Vec3::new(1.0, 2.0, 3.0), Vec3::new(-2.0, 0.5, 1.0)] {
            let at = Mat4::from_translation(Vec3::X) * one(scale, 0.7) * Mat4::from_rotation_x(0.4);
            let (outer, inner) = Place::split(at);
            let again = outer.matrix() * inner.unwrap().matrix();
            assert!(again.as_mat4().abs_diff_eq(at, 1e-5), "{again} {at}");
        }
        assert!(Place::split(one(Vec3::splat(-2.0), 0.3)).1.is_none());
    }

    #[test]
    fn angles_go_on_without_jumps() {
        let mut last = DVec3::ZERO;
        for step in 0..400 {
            let turn = DQuat::from_rotation_y(f64::from(step) * 0.05) * DQuat::from_rotation_x(0.2);
            let next = angles_near(turn, last);
            assert!(from_angles(next).dot(turn).abs() > 1.0 - 1e-9);
            assert!(next.distance(last) < 30.0, "{last} {next}");
            last = next;
        }
    }
}
