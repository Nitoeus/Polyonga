//! Distances and angles.

use crate::mesh::Bounds;
use glam::Vec3;

/// Angle at `corner` in degrees; zero when a point repeats.
pub fn angle(a: Vec3, corner: Vec3, b: Vec3) -> f32 {
    let (a, b) = (a - corner, b - corner);
    if a.length_squared() * b.length_squared() == 0.0 { 0.0 } else { a.angle_between(b).to_degrees() }
}

/// Free space between two boxes along each axis; negative where they overlap.
pub fn gaps(a: Bounds, b: Bounds) -> Vec3 {
    (b.min - a.max).max(a.min - b.max)
}
