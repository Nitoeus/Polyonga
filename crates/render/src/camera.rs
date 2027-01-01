use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Vec2, Vec3, Vec4Swizzles};
use polyonga_core::geometry::Bounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Perspective,
    Orthographic,
}

/// Camera that orbits a target point. Angles are in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov: f32,
    pub projection: Projection,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 0.6, 0.0),
            yaw: 0.65,
            pitch: 0.45,
            distance: 7.0,
            fov: 40f32.to_radians(),
            projection: Projection::Perspective,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    /// Point where the ray meets a plane, if it lies in front of the origin.
    pub fn hit_plane(&self, point: Vec3, normal: Vec3) -> Option<Vec3> {
        let slope = self.dir.dot(normal);
        if slope.abs() < 1e-5 {
            return None;
        }
        let t = (point - self.origin).dot(normal) / slope;
        (t > 0.0).then(|| self.origin + self.dir * t)
    }

    /// Position along the line `point + axis * t` that is closest to the ray.
    pub fn closest_on_line(&self, point: Vec3, axis: Vec3) -> Option<f32> {
        let w = self.origin - point;
        let b = self.dir.dot(axis);
        let denominator = 1.0 - b * b;
        (denominator > 1e-4).then(|| (axis.dot(w) - b * self.dir.dot(w)) / denominator)
    }
}

impl Camera {
    /// Direction from the target to the eye.
    pub fn backward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, cy * cp)
    }

    pub fn eye(&self) -> Vec3 {
        self.target + self.backward() * self.distance
    }

    pub fn right(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(cy, 0.0, -sy)
    }

    pub fn up(&self) -> Vec3 {
        self.backward().cross(self.right())
    }

    pub fn view(&self) -> Mat4 {
        view::look_to_mat4(self.eye(), -self.backward(), self.up())
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let far = self.distance * 30.0 + 200.0;
        let projection = match self.projection {
            Projection::Perspective => directx::perspective(self.fov, aspect, (self.distance * 0.02).max(0.005), far),
            Projection::Orthographic => {
                let h = self.half_height();
                directx::orthographic(-h * aspect, h * aspect, -h, h, -far, far)
            }
        };
        projection * self.view()
    }

    /// Half of the visible height at the target.
    pub fn half_height(&self) -> f32 {
        self.distance * (self.fov * 0.5).tan()
    }

    /// Ray through a point given in 0..1 coordinates with the origin at the top left.
    pub fn ray(&self, uv: Vec2, aspect: f32) -> Ray {
        let ndc = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
        let offset = (self.right() * ndc.x * aspect + self.up() * ndc.y) * self.half_height();
        match self.projection {
            Projection::Perspective => {
                let origin = self.eye();
                Ray { origin, dir: (self.target + offset - origin).normalize() }
            }
            Projection::Orthographic => {
                let back = self.distance * 10.0 + 100.0;
                Ray { origin: self.target + offset + self.backward() * back, dir: -self.backward() }
            }
        }
    }

    /// Screen position in 0..1 coordinates; `None` behind the camera.
    pub fn project(&self, point: Vec3, aspect: f32) -> Option<Vec2> {
        let clip = self.view_proj(aspect) * point.extend(1.0);
        (clip.w > 1e-5).then(|| {
            let ndc = clip.xy() / clip.w;
            Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)
        })
    }

    pub fn orbit(&mut self, delta: Vec2) {
        self.yaw -= delta.x;
        self.pitch = (self.pitch + delta.y).clamp(-1.55, 1.55);
    }

    /// Moves the target by a fraction of the visible height.
    pub fn pan(&mut self, delta: Vec2) {
        let scale = self.half_height() * 2.0;
        self.target += (self.up() * delta.y - self.right() * delta.x) * scale;
    }

    /// Moves to the right, up and forward, in parts of the distance to the target. Level
    /// steps stay at the same height, others go where the camera looks.
    pub fn travel(&mut self, way: Vec3, is_level: bool) {
        let (sy, cy) = self.yaw.sin_cos();
        let forward = if is_level { Vec3::new(-sy, 0.0, -cy) } else { -self.backward() };
        self.target += (self.right() * way.x + Vec3::Y * way.y + forward * way.z) * self.distance;
    }

    /// Turns the camera at its place, instead of around the target.
    pub fn look_around(&mut self, delta: Vec2) {
        let eye = self.eye();
        self.orbit(delta);
        self.target = eye - self.backward() * self.distance;
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(0.05, 2000.0);
    }

    /// Comes as close as it can with every point in view and a narrow edge around them.
    pub fn fit(&mut self, points: impl IntoIterator<Item = Vec3>, aspect: f32) {
        const EDGE: f32 = 0.92;
        let slope = (self.fov * 0.5).tan() * EDGE;
        let slopes = Vec2::new(slope * aspect, slope);
        let (right, up, back) = (self.right(), self.up(), self.backward());
        let narrows = if self.projection == Projection::Perspective { 1.0 } else { 0.0 };
        // How far each side of the view has to reach at depth zero.
        let (mut high, mut low) = (Vec2::NEG_INFINITY, Vec2::NEG_INFINITY);
        let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
        for point in points {
            let (across, depth) = (Vec2::new(point.dot(right), point.dot(up)), point.dot(back));
            let spread = slopes * depth * narrows;
            (high, low) = (high.max(across + spread), low.max(spread - across));
            (near, far) = (near.max(depth), far.min(depth));
        }
        if !(high + low).is_finite() || !near.is_finite() {
            return;
        }
        let (across, middle) = ((high - low) * 0.5, (near + far) * 0.5);
        let needed = ((high + low) * 0.5 / slopes).max_element();
        // Long models that point at the camera must not reach into it.
        let closest = ((near - middle) * 1.05 * narrows).max(0.05);
        self.distance = (needed - middle * narrows).max(closest);
        self.target = right * across.x + up * across.y + back * middle;
    }

    /// Moves back until the bounds fit into view.
    pub fn frame(&mut self, bounds: Bounds, aspect: f32) {
        if bounds.is_empty() {
            return;
        }
        self.target = bounds.center();
        let half = bounds.size() * 0.5;
        let (right, up, back) = (self.right(), self.up(), self.backward());
        let tan = (self.fov * 0.5).tan();
        let mut distance: f32 = 0.05;
        for i in 0..8 {
            let sign = |bit: u32| if i & bit == 0 { -1.0 } else { 1.0 };
            let corner = half * Vec3::new(sign(1), sign(2), sign(4));
            let depth = if self.projection == Projection::Perspective { corner.dot(back) } else { 0.0 };
            let needed = corner.dot(up).abs().max(corner.dot(right).abs() / aspect) / tan;
            distance = distance.max(needed + depth);
        }
        self.distance = distance * 1.15;
    }
}
