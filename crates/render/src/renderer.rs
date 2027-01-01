use crate::camera::Camera;
use crate::covers::Covers;
use crate::frame_data::{globals, instance_data, line_data, linear, palette_data};
use crate::ghosts::{self, Ghost, ghost_data};
use crate::light::Light;
use crate::meshes::Meshes;
use crate::pipelines::{Globals, InstanceData, Pipelines, SwatchUniform};
use crate::shadow::Shadow;
use crate::sheets::{self, Sheet, sheet_data};
use crate::target::Target;
use egui_wgpu::wgpu::{self, util::DeviceExt};
use glam::{Mat4, Vec3};
use polyonga_core::geometry::paint::{Area, Pixel};
use polyonga_core::geometry::{Bounds, Mesh, Normals, Uvs};
use polyonga_core::palette::MAX_SWATCHES;
use polyonga_core::{Evaluated, Instance, Palette, Picture};
use std::sync::Arc;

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
    pub light: Light,
    /// Soft light from the camera for sides away from the sun, as a part of the light of the sky.
    pub fill: f32,
    /// Lines hidden by surfaces in front of them.
    pub lines: &'a [Line],
    /// Lines that are always visible.
    pub lines_on_top: &'a [Line],
    pub ghosts: &'a [Ghost],
    /// Pictures behind or in front of the model.
    pub sheets: &'a [Sheet],
    pub pixels_per_point: f32,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    globals: wgpu::Buffer,
    palette: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    shadow: Shadow,
    meshes: Meshes,
    covers: Covers,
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
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &pipelines.globals_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: palette.as_entire_binding() },
            ],
        });
        let shadow = Shadow::new(&device, &pipelines);
        let meshes = Meshes::default();
        let covers = Covers::new(&device, &queue, &pipelines.cover_layout);
        Self { device, queue, pipelines, globals, palette, globals_group, shadow, meshes, covers }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Shows other places for some faces of a mesh that was drawn before, without sending
    /// the whole mesh again.
    pub fn patch(&mut self, shown: &Arc<Evaluated>, mesh: &Mesh, normals: Option<&Normals>, faces: &[u32]) {
        // Pictures stay on the faces while these move.
        self.meshes.patch(&self.queue, shown, mesh, normals, shown.uvs.as_ref(), faces);
    }

    /// The same for faces that show other places of the picture.
    pub fn patch_uvs(&mut self, shown: &Arc<Evaluated>, uvs: &Uvs, faces: &[u32]) {
        self.meshes.patch(&self.queue, shown, &shown.mesh, shown.normals.as_ref(), Some(uvs), faces);
    }

    /// Goes on with a patched mesh under the address of its finished copy.
    pub fn hand_over(&mut self, from: &Arc<Evaluated>, to: &Arc<Evaluated>) {
        self.meshes.hand_over(from, to);
    }

    /// Takes back every patch of a mesh.
    pub fn forget(&mut self, mesh: &Arc<Evaluated>) {
        self.meshes.forget(mesh);
    }

    /// Shows other pixels in an area of a picture that was drawn before.
    pub fn patch_picture(&mut self, shown: &Arc<Picture>, pixels: &[Pixel], area: Area) {
        self.covers.patch(&self.queue, shown, pixels, area);
    }

    /// Goes on with a patched picture under the address of its finished copy.
    pub fn hand_over_picture(&mut self, from: &Arc<Picture>, to: &Arc<Picture>) {
        self.covers.hand_over(from, to);
    }

    /// Takes back every patch of a picture.
    pub fn forget_picture(&mut self, picture: &Arc<Picture>) {
        self.covers.forget(picture);
    }

    /// Renders a frame and reads it back as RGBA pixels.
    pub fn render_image(&mut self, size: [u32; 2], frame: &Frame<'_>) -> Result<Vec<u8>, String> {
        let target = Target::new(&self.device, size);
        self.render(&target, frame);
        target.read(&self.device, &self.queue)
    }

    pub fn render(&mut self, target: &Target, frame: &Frame<'_>) {
        self.meshes.begin();
        self.covers.begin();
        let drawn: Vec<&Instance> = frame.instances.iter().filter(|i| !i.mesh.mesh.faces.is_empty()).collect();
        let ghosts = frame.ghosts.iter().map(|g| &g.instance);
        self.meshes.upload(&self.device, &self.queue, drawn.iter().copied().chain(ghosts).map(|i| &i.mesh));
        let covers = drawn.iter().filter_map(|i| i.cover.as_ref()).map(|c| &c.picture);
        for picture in covers.chain(frame.sheets.iter().map(|s| &s.picture)) {
            self.covers.upload(&self.device, &self.queue, &self.pipelines.cover_layout, picture);
        }
        let (globals, palette) = (globals(target, frame, &drawn), palette_data(frame.palette));
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.queue.write_buffer(&self.palette, 0, bytemuck::cast_slice(&palette));
        let needs_shadow = self.shadow.update(&globals, &palette, &drawn, &self.meshes);
        let everything = vec![true; drawn.len()];
        let view_proj = Mat4::from_cols_array_2d(&globals.view_proj);
        let seen: Vec<bool> = drawn.iter().map(|i| is_seen(view_proj, i.bounds())).collect();
        let instances: Vec<InstanceData> = drawn.iter().map(|i| instance_data(i)).collect();
        let instances = self.vertex_buffer("instances", &instances);
        let ghosts = self.vertex_buffer("ghosts", &ghost_data(frame.ghosts));
        let sheets = self.vertex_buffer("sheets", &sheet_data(frame.sheets));
        let lines = self.vertex_buffer("lines", &line_data(frame.lines));
        let lines_on_top = self.vertex_buffer("lines on top", &line_data(frame.lines_on_top));

        let mut encoder = self.device.create_command_encoder(&Default::default());
        if needs_shadow {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: Some(clear_depth(&self.shadow.view)),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipelines.shadow);
            pass.set_bind_group(0, &self.globals_group, &[]);
            self.draw_meshes(&mut pass, instances.as_ref(), &drawn, &everything, false);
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
            pass.set_bind_group(1, &self.shadow.group, &[]);
            let (pipelines, covers) = (&self.pipelines, &self.covers);
            sheets::draw(&mut pass, pipelines, covers, sheets.as_ref(), frame.sheets, false);
            pass.set_pipeline(&self.pipelines.mesh);
            self.draw_meshes(&mut pass, instances.as_ref(), &drawn, &seen, true);
            if frame.backdrop.grid[3] > 0.0 || frame.backdrop.ground_shadow > 0.0 {
                pass.set_pipeline(&self.pipelines.ground);
                pass.draw(0..4, 0..1);
            }
            self.draw_glass(&mut pass, instances.as_ref(), &drawn, frame);
            ghosts::draw(&mut pass, &self.pipelines, &self.meshes, ghosts.as_ref(), frame.ghosts);
            sheets::draw(&mut pass, pipelines, covers, sheets.as_ref(), frame.sheets, true);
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

    fn draw_meshes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        buffer: Option<&wgpu::Buffer>,
        drawn: &[&Instance],
        seen: &[bool],
        with_covers: bool,
    ) {
        let Some(buffer) = buffer else { return };
        pass.set_vertex_buffer(1, buffer.slice(..));
        let mut is_plain = false;
        for (i, instance) in drawn.iter().enumerate().filter(|(i, _)| seen[*i]) {
            // Most objects have no picture, and nothing has to change between those.
            let cover = instance.cover.as_ref();
            if with_covers && (cover.is_some() || !is_plain) {
                pass.set_bind_group(2, self.covers.get(cover), &[]);
                is_plain = cover.is_none();
            }
            self.draw_mesh(pass, instance, i as u32);
        }
    }

    fn draw_mesh(&self, pass: &mut wgpu::RenderPass<'_>, instance: &Instance, index: u32) {
        if let Some((mesh, count)) = self.meshes.get(&instance.mesh) {
            pass.set_vertex_buffer(0, mesh.slice(..));
            pass.draw(0..count, index..index + 1);
        }
    }

    /// See-through surfaces, the farthest object first and of each one the inside first.
    fn draw_glass(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        buffer: Option<&wgpu::Buffer>,
        drawn: &[&Instance],
        frame: &Frame<'_>,
    ) {
        let Some(buffer) = buffer else { return };
        let is_clear = |swatch: u16| !frame.palette.get(swatch).is_solid();
        let nearness = |i: &Instance| i.bounds().center().dot(frame.camera.backward());
        let clear = drawn.iter().enumerate().filter(|(_, i)| self.meshes.has(&i.mesh, is_clear));
        let mut order: Vec<(usize, f32)> = clear.map(|(n, i)| (n, nearness(i))).collect();
        order.sort_by(|a, b| a.1.total_cmp(&b.1));
        pass.set_vertex_buffer(1, buffer.slice(..));
        for (i, _) in order {
            pass.set_bind_group(2, self.covers.get(drawn[i].cover.as_ref()), &[]);
            // Mirroring swaps the inside and the outside.
            let is_mirrored = drawn[i].world.determinant() < 0.0;
            for side in [usize::from(is_mirrored), usize::from(!is_mirrored)] {
                pass.set_pipeline(&self.pipelines.glass[side]);
                self.draw_mesh(pass, drawn[i], i as u32);
            }
        }
    }
}

/// Whether any part of a box may be inside of the picture.
fn is_seen(view_proj: Mat4, bounds: Bounds) -> bool {
    let corners = bounds.corners().map(|c| view_proj * c.extend(1.0));
    let is_beyond = |side: fn(glam::Vec4) -> bool| corners.iter().all(|&c| side(c));
    !(is_beyond(|c| c.x < -c.w)
        || is_beyond(|c| c.x > c.w)
        || is_beyond(|c| c.y < -c.w)
        || is_beyond(|c| c.y > c.w)
        || is_beyond(|c| c.z < 0.0)
        || is_beyond(|c| c.z > c.w))
}

fn clear_depth(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
        stencil_ops: None,
    }
}
