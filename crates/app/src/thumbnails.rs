use eframe::egui::{Context, TextureId};
use eframe::egui_wgpu::RenderState;
use egui_wgpu::wgpu::FilterMode;
use glam::Vec3;
use polyonga_core::geometry::Bounds;
use polyonga_core::library::Part;
use polyonga_core::{Document, Evaluator, Lang};
use polyonga_render::{Backdrop, Camera, Frame, Renderer, Target};
use std::collections::HashMap;

const SIZE: u32 = 168;
/// Thumbnails rendered per frame, so that opening a big kit does not stutter.
const PER_FRAME: usize = 3;

/// Small pictures of library parts, rendered when they are first shown.
pub struct Thumbnails {
    render_state: RenderState,
    /// The target owns the texture that egui samples.
    ready: HashMap<String, (TextureId, Target)>,
    budget: usize,
}

impl Thumbnails {
    pub fn new(render_state: RenderState) -> Self {
        Self { render_state, ready: HashMap::new(), budget: PER_FRAME }
    }

    pub fn begin_frame(&mut self) {
        self.budget = PER_FRAME;
    }

    /// Forgets all pictures, for example after a part was replaced.
    pub fn clear(&mut self) {
        let mut egui_renderer = self.render_state.renderer.write();
        for (_, (texture, _)) in self.ready.drain() {
            egui_renderer.free_texture(&texture);
        }
    }

    pub fn get(&mut self, ctx: &Context, renderer: &mut Renderer, key: &str, part: &Part) -> Option<TextureId> {
        if let Some((texture, _)) = self.ready.get(key) {
            return Some(*texture);
        }
        if self.budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.budget -= 1;
        let mut doc = Document::default();
        if let Err(e) = doc.add_part(part, Vec3::ZERO, Lang::En) {
            polyonga_core::log::write(format!("thumbnail of {key}: {e}"));
            return None;
        }
        let mut instances = Evaluator::default().scene(&doc);
        instances.retain(|i| !i.is_operand);
        let bounds = instances.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
        let mut camera = Camera::default();
        camera.frame(bounds, 1.0);
        let device = &self.render_state.device;
        let target = Target::new(device, [SIZE, SIZE]);
        let frame = Frame {
            camera,
            instances: &instances,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Default::default(),
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        renderer.render(&target, &frame);
        let mut egui_renderer = self.render_state.renderer.write();
        let texture = egui_renderer.register_native_texture(device, &target.sample_view, FilterMode::Linear);
        self.ready.insert(key.to_owned(), (texture, target));
        Some(texture)
    }
}
