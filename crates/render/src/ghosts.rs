//! Faint copies of a model, such as its poses before and after the current one.

use crate::frame_data::{instance_data, linear};
use crate::meshes::Meshes;
use crate::pipelines::{InstanceData, Pipelines};
use egui_wgpu::wgpu;
use polyonga_core::Instance;

#[derive(Clone)]
pub struct Ghost {
    pub instance: Instance,
    /// sRGB color with alpha.
    pub color: [f32; 4],
}

/// The color takes the place of the numbers that ghosts do not need.
pub(crate) fn ghost_data(ghosts: &[Ghost]) -> Vec<InstanceData> {
    let data = |ghost: &Ghost| {
        let [r, g, b, a] = ghost.color;
        let mut data = instance_data(&ghost.instance);
        for (axis, part) in data.normal.iter_mut().zip(linear([r, g, b])) {
            axis[3] = part;
        }
        data.repeat = a;
        data
    };
    ghosts.iter().map(data).collect()
}

/// They hide nothing and throw no shadows.
pub(crate) fn draw(
    pass: &mut wgpu::RenderPass<'_>,
    pipelines: &Pipelines,
    meshes: &Meshes,
    buffer: Option<&wgpu::Buffer>,
    ghosts: &[Ghost],
) {
    let Some(buffer) = buffer else { return };
    pass.set_vertex_buffer(1, buffer.slice(..));
    for (i, ghost) in ghosts.iter().enumerate() {
        let Some((mesh, count)) = meshes.get(&ghost.instance.mesh) else { continue };
        // Mirroring swaps the inside and the outside.
        let is_mirrored = ghost.instance.world.determinant() < 0.0;
        pass.set_pipeline(&pipelines.ghost[usize::from(is_mirrored)]);
        pass.set_vertex_buffer(0, mesh.slice(..));
        pass.draw(0..count, i as u32..i as u32 + 1);
    }
}
