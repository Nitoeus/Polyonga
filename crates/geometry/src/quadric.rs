//! Sums of squared distances to planes, which tell how far a merged vertex is off.

use glam::{DMat3, DVec3};

#[derive(Clone, Copy)]
pub struct Quadric {
    a: DMat3,
    b: DVec3,
    c: f64,
}

impl Quadric {
    /// Without any plane, every place is right.
    pub const EMPTY: Self = Self { a: DMat3::ZERO, b: DVec3::ZERO, c: 0.0 };

    pub fn plane(normal: DVec3, point: DVec3, weight: f64) -> Self {
        let d = -normal.dot(point);
        let a = DMat3::from_cols(normal * normal.x, normal * normal.y, normal * normal.z);
        Self { a: a * weight, b: normal * (d * weight), c: d * d * weight }
    }

    pub fn add(&mut self, other: &Self) {
        self.a += other.a;
        self.b += other.b;
        self.c += other.c;
    }

    pub fn error(&self, p: DVec3) -> f64 {
        (p.dot(self.a * p) + 2.0 * self.b.dot(p) + self.c).max(0.0)
    }

    /// Place with the smallest error; `None` when it is not clearly a single point.
    pub fn best(&self) -> Option<DVec3> {
        let size = self.a.x_axis.x + self.a.y_axis.y + self.a.z_axis.z;
        let is_clear = self.a.determinant() > 1e-4 * (size / 3.0).powi(3);
        (size > 0.0 && is_clear).then(|| self.a.inverse() * -self.b).filter(|p| p.is_finite())
    }
}
