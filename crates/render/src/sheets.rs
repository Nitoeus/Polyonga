//! Flat pictures in the world, such as drawings to model after.

use crate::covers::Covers;
use crate::pipelines::{LineData, Pipelines};
use egui_wgpu::wgpu;
use glam::Vec3;
use polyonga_core::Picture;
use std::sync::Arc;

/// A picture without light and shadow.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub picture: Arc<Picture>,
    pub center: Vec3,
    /// From the center to the right and to the upper edge.
    pub right: Vec3,
    pub up: Vec3,
    pub opacity: f32,
    /// Covers the model instead of lying behind everything.
    pub in_front: bool,
}

impl PartialEq for Sheet {
    fn eq(&self, other: &Self) -> bool {
        let place = |s: &Self| (s.center, s.right, s.up, s.opacity, s.in_front);
        Arc::ptr_eq(&self.picture, &other.picture) && place(self) == place(other)
    }
}

/// The layout of lines has room for all of it.
pub(crate) fn sheet_data(sheets: &[Sheet]) -> Vec<LineData> {
    let data = |s: &Sheet| LineData {
        a: s.center.extend(s.opacity).to_array(),
        b: s.right.extend(0.0).to_array(),
        color: s.up.extend(0.0).to_array(),
    };
    sheets.iter().map(data).collect()
}

/// Draws those behind the model, or those in front of it.
pub(crate) fn draw(
    pass: &mut wgpu::RenderPass<'_>,
    pipelines: &Pipelines,
    covers: &Covers,
    buffer: Option<&wgpu::Buffer>,
    sheets: &[Sheet],
    in_front: bool,
) {
    let Some(buffer) = buffer else { return };
    for (i, sheet) in sheets.iter().enumerate().filter(|(_, s)| s.in_front == in_front) {
        pass.set_pipeline(&pipelines.sheet);
        pass.set_bind_group(2, covers.picture(&sheet.picture), &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..4, i as u32..i as u32 + 1);
    }
}
