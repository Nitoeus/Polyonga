//! Turns a frame into the data that the shaders read.

use crate::camera::Projection;
use crate::pipelines::{Globals, InstanceData, LineData, SHADOW_SIZE, SwatchUniform};
use crate::renderer::{Frame, Line};
use crate::target::Target;
use glam::camera::rh::{proj::directx, view};
use glam::{Vec3, Vec4};
use polyonga_core::geometry::Bounds;
use polyonga_core::palette::MAX_SWATCHES;
use polyonga_core::{Instance, Palette};
pub fn linear(color: [f32; 3]) -> [f32; 3] {
    color.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
}
pub fn globals(target: &Target, frame: &Frame<'_>, drawn: &[&Instance]) -> Globals {
    let camera = &frame.camera;
    let bounds = drawn.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
    let radius = (bounds.size().length() * 0.5).max(0.5) * 1.02;
    let rays = frame.light.rays();
    let sun = rays.direction;
    let light = directx::orthographic(-radius, radius, -radius, radius, 0.0, radius * 2.0)
        * view::look_to_mat4(bounds.center() + sun * radius, -sun, Vec3::X);
    let [r, g, b] = linear([frame.backdrop.grid[0], frame.backdrop.grid[1], frame.backdrop.grid[2]]);
    let is_ortho = camera.projection == Projection::Orthographic;
    // The grid has to reach past the model, or its shadows would be cut off.
    let offset = (bounds.center() - camera.target).length();
    let reach = (camera.distance * 4.0).max((offset + radius) * 3.0).max(12.0);
    Globals {
        view_proj: camera.view_proj(target.aspect()).to_cols_array_2d(),
        light_view_proj: light.to_cols_array_2d(),
        eye: camera.eye().extend(1.0).to_array(),
        back: camera.backward().extend(f32::from(is_ortho)).to_array(),
        sun: sun.extend(rays.shine).to_array(),
        sun_color: rays.sun.extend(frame.fill).to_array(),
        sky_color: rays.sky.extend(0.0).to_array(),
        ground_color: rays.ground.extend(0.0).to_array(),
        screen: [target.size[0] as f32, target.size[1] as f32, frame.pixels_per_point, 1.0 / SHADOW_SIZE as f32],
        grid: [r, g, b, frame.backdrop.grid[3]],
        ground: [camera.target.x, camera.target.z, reach, frame.backdrop.ground_shadow],
    }
}

pub fn palette_data(palette: &Palette) -> Vec<SwatchUniform> {
    let swatches = palette.swatches.iter().take(MAX_SWATCHES);
    swatches
        .map(|s| {
            let [r, g, b] = s.color.linear();
            SwatchUniform { color: [r, g, b, s.roughness], params: [s.metallic, s.emissive, s.opacity, 0.0] }
        })
        .collect()
}

pub fn instance_data(instance: &Instance) -> InstanceData {
    let normal = instance.world.inverse().transpose();
    let axis = |v: Vec4| [v.x, v.y, v.z, 0.0];
    InstanceData {
        model: instance.world.to_cols_array_2d(),
        normal: [axis(normal.x_axis), axis(normal.y_axis), axis(normal.z_axis)],
        repeat: instance.cover.as_ref().map_or(1.0, |c| c.repeat),
    }
}

pub fn line_data(lines: &[Line]) -> Vec<LineData> {
    // Thousands of lines share one color, and turning it into a linear one takes time.
    let mut last = ([0.0; 3], linear([0.0; 3]));
    lines
        .iter()
        .map(|l| {
            let color = [l.color[0], l.color[1], l.color[2]];
            if color != last.0 {
                last = (color, linear(color));
            }
            let [r, g, b] = last.1;
            LineData { a: l.a.extend(l.width).to_array(), b: l.b.extend(0.0).to_array(), color: [r, g, b, l.color[3]] }
        })
        .collect()
}
