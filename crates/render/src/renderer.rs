use crate::camera::{Camera, Projection};
use crate::pipelines::{Globals, InstanceData, LineData, Pipelines, SHADOW_SIZE, SwatchUniform, Vertex};
use crate::target::{DEPTH_FORMAT, Target};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use glam::camera::rh::{proj::directx, view};
use glam::{Vec3, Vec4};
use polyonga_core::geometry::Bounds;
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::palette::MAX_SWATCHES;
use polyonga_core::{Evaluated, Instance, Palette};
use std::collections::HashMap;
use std::sync::Arc;

/// Renders until an unused mesh is dropped from GPU memory.
const MESH_LIFETIME: u64 = 240;

/// World-space line. Equal end points draw a square dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub a: Vec3,
    pub b: Vec3,
    /// sRGB color with alpha.
    pub color: [f32; 4],
    /// Width in points.
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    /// sRGB clear color; `None` leaves the background transparent.
    pub color: Option<[f32; 3]>,
    /// sRGB grid color with strength.
    pub grid: [f32; 4],
    pub ground_shadow: f32,
}

impl Backdrop {
    pub const TRANSPARENT: Self = Self { color: None, grid: [0.0; 4], ground_shadow: 0.0 };
}

pub struct Frame<'a> {
    pub camera: Camera,
    pub instances: &'a [Instance],
    pub palette: &'a Palette,
    pub backdrop: Backdrop,
    /// Lines hidden by surfaces in front of them.
    pub lines: &'a [Line],
    /// Lines that are always visible.
    pub lines_on_top: &'a [Line],
    pub pixels_per_point: f32,
}

struct GpuMesh {
    buffer: wgpu::Buffer,
    count: u32,
    last_used: u64,
    /// Keeps the address used as cache key from being reused.
    _source: Arc<Evaluated>,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    globals: wgpu::Buffer,
    palette: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    surface_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    /// Keyed by the address of the evaluated mesh.
    meshes: HashMap<usize, GpuMesh>,
    clock: u64,
}

fn linear(color: [f32; 3]) -> [f32; 3] {
    color.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
}

impl Renderer {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let pipelines = Pipelines::new(&device);
        let uniform = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = uniform("globals", size_of::<Globals>());
        let palette = uniform("palette", size_of::<SwatchUniform>() * MAX_SWATCHES);
        let shadow_map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_map.create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &pipelines.globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let surface_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("surface"),
            layout: &pipelines.surface_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: palette.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });
        let meshes = HashMap::new();
        Self { device, queue, pipelines, globals, palette, globals_group, surface_group, shadow_view, meshes, clock: 0 }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Renders a frame and reads it back as RGBA pixels.
    pub fn render_image(&mut self, size: [u32; 2], frame: &Frame<'_>) -> Result<Vec<u8>, String> {
        let target = Target::new(&self.device, size);
        self.render(&target, frame);
        target.read(&self.device, &self.queue)
    }

    pub fn render(&mut self, target: &Target, frame: &Frame<'_>) {
        self.clock += 1;
        let drawn: Vec<&Instance> = frame.instances.iter().filter(|i| !i.mesh.mesh.faces.is_empty()).collect();
        for instance in &drawn {
            self.upload(&instance.mesh);
        }
        self.meshes.retain(|_, m| self.clock - m.last_used < MESH_LIFETIME);
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals(target, frame, &drawn)));
        self.queue.write_buffer(&self.palette, 0, bytemuck::cast_slice(&palette_data(frame.palette)));
        let instances: Vec<InstanceData> = drawn.iter().map(|i| instance_data(i)).collect();
        let instances = self.vertex_buffer("instances", &instances);
        let lines = self.vertex_buffer("lines", &line_data(frame.lines));
        let lines_on_top = self.vertex_buffer("lines on top", &line_data(frame.lines_on_top));

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: Some(clear_depth(&self.shadow_view)),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines.shadow);
            pass.set_bind_group(0, &self.globals_group, &[]);
            self.draw_meshes(&mut pass, instances.as_ref(), &drawn);
        }
        {
            let clear = frame.backdrop.color.map_or(wgpu::Color::TRANSPARENT, |c| {
                let [r, g, b] = linear(c).map(f64::from);
                wgpu::Color { r, g, b, a: 1.0 }
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.color_view,
                    depth_slice: None,
                    resolve_target: Some(&target.resolve_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(clear_depth(&target.depth_view)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_bind_group(1, &self.surface_group, &[]);
            pass.set_pipeline(&self.pipelines.mesh);
            self.draw_meshes(&mut pass, instances.as_ref(), &drawn);
            if frame.backdrop.grid[3] > 0.0 || frame.backdrop.ground_shadow > 0.0 {
                pass.set_pipeline(&self.pipelines.ground);
                pass.draw(0..4, 0..1);
            }
            for (pipeline, buffer, count) in [
                (&self.pipelines.line, lines, frame.lines.len()),
                (&self.pipelines.line_on_top, lines_on_top, frame.lines_on_top.len()),
            ] {
                if let Some(buffer) = buffer {
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..4, 0..count as u32);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    fn vertex_buffer<T: bytemuck::Pod>(&self, label: &str, data: &[T]) -> Option<wgpu::Buffer> {
        (!data.is_empty()).then(|| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(data),
                usage: wgpu::BufferUsages::VERTEX,
            })
        })
    }

    fn draw_meshes(&self, pass: &mut wgpu::RenderPass<'_>, buffer: Option<&wgpu::Buffer>, drawn: &[&Instance]) {
        let Some(buffer) = buffer else { return };
        pass.set_vertex_buffer(1, buffer.slice(..));
        for (i, instance) in drawn.iter().enumerate() {
            if let Some(mesh) = self.meshes.get(&mesh_key(&instance.mesh)) {
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                pass.draw(0..mesh.count, i as u32..i as u32 + 1);
            }
        }
    }

    fn upload(&mut self, source: &Arc<Evaluated>) {
        let key = mesh_key(source);
        if let Some(mesh) = self.meshes.get_mut(&key) {
            mesh.last_used = self.clock;
            return;
        }
        let mut vertices = Vec::new();
        for (i, face) in source.mesh.faces.iter().enumerate() {
            let normal = source.mesh.face_normal(i).to_array();
            let swatch = u32::from(source.swatches[i]);
            for v in triangulate(&source.mesh, &face.verts).into_iter().flatten() {
                vertices.push(Vertex { position: source.mesh.positions[v as usize].to_array(), normal, swatch });
            }
        }
        if let Some(buffer) = self.vertex_buffer("mesh", &vertices) {
            let count = vertices.len() as u32;
            self.meshes.insert(key, GpuMesh { buffer, count, last_used: self.clock, _source: source.clone() });
        }
    }
}

fn mesh_key(mesh: &Arc<Evaluated>) -> usize {
    Arc::as_ptr(mesh) as usize
}

fn clear_depth(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
        stencil_ops: None,
    }
}

fn globals(target: &Target, frame: &Frame<'_>, drawn: &[&Instance]) -> Globals {
    let camera = &frame.camera;
    let bounds = drawn.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
    let radius = (bounds.size().length() * 0.5).max(0.5) * 1.02;
    let sun = Vec3::new(0.45, 0.85, 0.5).normalize();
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
        sun: sun.extend(0.0).to_array(),
        screen: [target.size[0] as f32, target.size[1] as f32, frame.pixels_per_point, 1.0 / SHADOW_SIZE as f32],
        grid: [r, g, b, frame.backdrop.grid[3]],
        ground: [camera.target.x, camera.target.z, reach, frame.backdrop.ground_shadow],
    }
}

fn palette_data(palette: &Palette) -> Vec<SwatchUniform> {
    let swatches = palette.swatches.iter().take(MAX_SWATCHES);
    swatches
        .map(|s| {
            let [r, g, b] = s.color.linear();
            SwatchUniform { color: [r, g, b, s.roughness], params: [s.metallic, s.emissive, 0.0, 0.0] }
        })
        .collect()
}

fn instance_data(instance: &Instance) -> InstanceData {
    let normal = instance.world.inverse().transpose();
    let axis = |v: Vec4| [v.x, v.y, v.z, 0.0];
    InstanceData {
        model: instance.world.to_cols_array_2d(),
        normal: [axis(normal.x_axis), axis(normal.y_axis), axis(normal.z_axis)],
        tint: [0.0; 4],
    }
}

fn line_data(lines: &[Line]) -> Vec<LineData> {
    lines
        .iter()
        .map(|l| {
            let [r, g, b] = linear([l.color[0], l.color[1], l.color[2]]);
            LineData { a: l.a.extend(l.width).to_array(), b: l.b.extend(0.0).to_array(), color: [r, g, b, l.color[3]] }
        })
        .collect()
}
