//! The picture of the scene as the sun sees it, which tells where shadows are.

use crate::meshes::Meshes;
use crate::pipelines::{Globals, Pipelines, SHADOW_SIZE, SwatchUniform};
use crate::target::DEPTH_FORMAT;
use egui_wgpu::wgpu;
use glam::Mat4;
use polyonga_core::Instance;
use std::sync::Arc;

/// Everything that the picture depends on.
#[derive(PartialEq)]
struct Content {
    light: [[f32; 4]; 4],
    /// Address and place of every mesh. The addresses stay taken while the meshes are drawn.
    meshes: Vec<(usize, Mat4)>,
    /// Colors that are too clear for a shadow.
    clear: Vec<bool>,
    /// Changes to meshes that keep their address.
    changes: u64,
}

pub struct Shadow {
    pub view: wgpu::TextureView,
    pub group: wgpu::BindGroup,
    shown: Option<Content>,
}

impl Shadow {
    pub fn new(device: &wgpu::Device, pipelines: &Pipelines) -> Self {
        let map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = map.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("surface"),
            layout: &pipelines.surface_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        Self { view, group, shown: None }
    }

    /// Whether the picture has to be drawn again, which is not the case while only the camera
    /// moves. Expects that it is then done.
    pub fn update(
        &mut self,
        globals: &Globals,
        palette: &[SwatchUniform],
        drawn: &[&Instance],
        meshes: &Meshes,
    ) -> bool {
        let content = Content {
            light: globals.light_view_proj,
            meshes: drawn.iter().map(|i| (Arc::as_ptr(&i.mesh) as usize, i.world)).collect(),
            clear: palette.iter().map(|s| s.params[2] < 0.5).collect(),
            changes: meshes.changes(),
        };
        let is_new = self.shown.as_ref() != Some(&content);
        self.shown = Some(content);
        is_new
    }
}
