//! Square pictures of a whole model, from one side or all around it.

use crate::{Backdrop, Camera, Frame, Light, Renderer};
use polyonga_core::geometry::Bounds;
use polyonga_core::{Instance, Palette};

/// Pictures of a turning model for every second.
pub const TURNTABLE_FPS: u16 = 24;
/// Largest picture of a turning model, because there are many of them.
pub const TURNTABLE_SIZE: u32 = 1024;

/// Pictures for a full turn in this time.
pub fn turntable_frames(seconds: f32) -> u32 {
    (seconds.clamp(1.0, 20.0) * f32::from(TURNTABLE_FPS)).round() as u32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Direction and kind of view; the distance follows from the model.
    pub camera: Camera,
    pub size: u32,
    /// Background; `None` is transparent.
    pub color: Option<[f32; 3]>,
    pub shadow: bool,
    pub light: Light,
}

impl Shot {
    /// Cameras evenly around the model. All of them use the same scale, so that it does not
    /// jump from one picture to the next.
    pub fn around(&self, instances: &[Instance], count: u32) -> Result<Vec<Camera>, String> {
        let bounds = instances.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
        if bounds.is_empty() {
            return Err("there is nothing to show".into());
        }
        let turned = |i: u32| {
            let mut camera = self.camera;
            camera.yaw += i as f32 / count as f32 * std::f32::consts::TAU;
            camera.frame(bounds, 1.0);
            camera
        };
        let mut cameras: Vec<Camera> = (0..count).map(turned).collect();
        let distance = cameras.iter().map(|c| c.distance).fold(0.0, f32::max);
        cameras.iter_mut().for_each(|c| c.distance = distance);
        Ok(cameras)
    }

    /// RGBA pixels as seen by one of the cameras.
    pub fn take(
        &self,
        renderer: &mut Renderer,
        camera: Camera,
        instances: &[Instance],
        palette: &Palette,
    ) -> Result<Vec<u8>, String> {
        let backdrop =
            Backdrop { color: self.color, ground_shadow: if self.shadow { 0.3 } else { 0.0 }, ..Backdrop::TRANSPARENT };
        let frame = Frame {
            camera,
            instances,
            palette,
            backdrop,
            light: self.light,
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        renderer.render_image([self.size; 2], &frame)
    }
}
