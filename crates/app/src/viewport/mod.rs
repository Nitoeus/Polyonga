//! The 3D view.

mod context_menu;
mod drag;
mod fly;
mod ghosts;
mod gizmo;
mod grip;
mod input;
mod knife;
mod lining;
mod measured_cut;
mod measuring;
mod mesh_input;
mod mirror;
mod moving;
mod opening;
mod outline;
mod overlay;
mod paint;
mod painting;
mod reference;
mod rigging;
mod scattering;
mod sculpting;
mod selecting;
mod snap;
mod typing;
mod weighting;

pub use fly::arrows_move_things;
pub use input::ViewInput;
pub use typing::Typing;

use crate::editor::Editor;
use crate::reference::sheets;
use crate::theme::{self, PANEL_RADIUS, Theme};
use eframe::egui::{self, Pos2, Rect, Sense, TextureId, Ui, pos2, vec2};
use eframe::egui_wgpu::RenderState;
use egui_wgpu::wgpu;
use glam::{Mat4, Vec2, Vec3};
use polyonga_core::{Cover, Evaluated, Instance, Palette, Picture, Session};
use polyonga_render::{Backdrop, Camera, Frame, Light, Line, Ray, Renderer, Sheet, Target};
use std::sync::Arc;

/// Converts between the screen and the scene.
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub rect: Rect,
    pub camera: Camera,
}

impl View {
    pub fn aspect(&self) -> f32 {
        self.rect.aspect_ratio()
    }

    pub fn ray(&self, pos: Pos2) -> Ray {
        let uv = (pos - self.rect.min) / self.rect.size();
        self.camera.ray(Vec2::new(uv.x, uv.y), self.aspect())
    }

    pub fn project(&self, point: Vec3) -> Option<Pos2> {
        let uv = self.camera.project(point, self.aspect())?;
        Some(pos2(self.rect.left() + uv.x * self.rect.width(), self.rect.top() + uv.y * self.rect.height()))
    }

    /// World length that covers one point on the screen at a position.
    pub fn unit(&self, at: Vec3) -> f32 {
        let per_point = self.camera.half_height() * 2.0 / self.rect.height();
        match self.camera.projection {
            polyonga_render::Projection::Orthographic => per_point,
            polyonga_render::Projection::Perspective => {
                let depth = (self.camera.eye() - at).dot(self.camera.backward()).max(0.01);
                per_point * depth / self.camera.distance
            }
        }
    }
}

/// Everything that decides how the image looks. The scene is only rendered again when
/// this changes.
#[derive(PartialEq)]
struct Drawn {
    camera: Camera,
    instances: Vec<(usize, Mat4, Option<Cover>)>,
    palette: Palette,
    backdrop: Backdrop,
    light: Light,
    lines: Vec<Line>,
    lines_on_top: Vec<Line>,
    ghosts: Vec<(usize, Mat4)>,
    sheets: Vec<Sheet>,
    pixels_per_point: f32,
    patches: u64,
}

pub struct Viewport {
    render_state: RenderState,
    renderer: Renderer,
    target: Option<(Target, TextureId)>,
    drawn: Option<Drawn>,
    input: ViewInput,
    edges: outline::EdgeCache,
    ghosts: ghosts::Ghosts,
    /// Mesh whose copy on the graphics card shows a stroke that is not finished.
    patched: Option<Arc<Evaluated>>,
    /// Picture whose copy on the graphics card shows a stroke, and who painted it.
    painted: Option<(Arc<Picture>, Arc<()>)>,
    /// Number of changes to such copies.
    patches: u64,
}

impl Viewport {
    pub fn new(render_state: RenderState) -> Self {
        let renderer = Renderer::new(render_state.device.clone(), render_state.queue.clone());
        Self {
            render_state,
            renderer,
            target: None,
            drawn: None,
            input: ViewInput::default(),
            edges: Default::default(),
            ghosts: Default::default(),
            patched: None,
            painted: None,
            patches: 0,
        }
    }

    /// Shared with thumbnails and picture export.
    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// Draws the view and handles its input. Returns the used area.
    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, session: &mut Session) -> Rect {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size().max(vec2(64.0, 64.0)), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "3D view"));
        ed.aspect = rect.aspect_ratio();
        self.input.update(ui, &response, rect, ed, session);
        self.show_strokes(ed);
        self.show_paint(ed);

        let view = View { rect, camera: ed.camera };
        let theme = ed.theme();
        let overlay = overlay::build(ed, session, &view, &self.input, &mut self.edges);
        let texture = self.draw(ui, ed, session, rect, &theme, overlay.lines, overlay.lines_on_top);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let image = egui::epaint::RectShape::filled(rect, PANEL_RADIUS, egui::Color32::WHITE);
        ui.painter().add(image.with_texture(texture, uv));
        let painter = ui.painter_at(rect);
        painter.extend(overlay.shapes);
        self.input.paint(&painter, &view, ed, session, &theme);
        let edge = egui::Stroke::new(1.0, theme.panel_edge);
        painter.rect_stroke(rect, PANEL_RADIUS, edge, egui::StrokeKind::Inside);
        context_menu::show(&response, self.input.asks_menu, ed, session);
        rect
    }

    #[expect(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        ui: &Ui,
        ed: &mut Editor,
        session: &Session,
        rect: Rect,
        theme: &Theme,
        lines: Vec<Line>,
        lines_on_top: Vec<Line>,
    ) -> TextureId {
        let pixels_per_point = ui.ctx().pixels_per_point();
        let size = [rect.width(), rect.height()].map(|s| (s * pixels_per_point).round().max(1.0) as u32);
        let mut instances: Vec<Instance> = ed.scene(session).iter().filter(|i| !i.is_operand).cloned().collect();
        let mut palette = &session.doc().palette;
        if let Some(placing) = &ed.placing {
            instances.extend(placing.instances());
            palette = &placing.palette;
        }
        let bone = ed.rigging.bone.zip(ed.weighting.body.as_ref());
        let bone = bone.and_then(|(bone, body)| body.rig.index(bone)).map(|i| i as u16);
        let shown = self.show_weights(&mut ed.weighting, bone, &mut instances, palette);
        let palette = shown.as_ref().unwrap_or(palette);
        let ghosts = self.ghosts.update(ed, session);
        let drawn = Drawn {
            camera: ed.camera,
            instances: instances.iter().map(|i| (Arc::as_ptr(&i.mesh) as usize, i.world, i.cover.clone())).collect(),
            palette: palette.clone(),
            backdrop: Backdrop {
                color: Some(theme::to_array(theme.sky)),
                grid: theme::line_color(theme.grid, if theme.dark { 0.45 } else { 0.55 }),
                ground_shadow: if theme.dark { 0.38 } else { 0.28 },
            },
            light: ed.settings.light,
            lines,
            lines_on_top,
            ghosts: ghosts.iter().map(|g| (Arc::as_ptr(&g.instance.mesh) as usize, g.instance.world)).collect(),
            sheets: sheets(ed, session.doc()),
            pixels_per_point,
            patches: self.patches,
        };
        let resized = self.target.as_ref().is_none_or(|(t, _)| t.size != size);
        if resized {
            self.resize(size);
        }
        let (target, texture) = self.target.as_ref().expect("resize creates the target");
        if resized || self.drawn.as_ref() != Some(&drawn) {
            let frame = Frame {
                camera: drawn.camera,
                instances: &instances,
                palette: &drawn.palette,
                backdrop: drawn.backdrop,
                light: drawn.light,
                fill: 0.0,
                lines: &drawn.lines,
                lines_on_top: &drawn.lines_on_top,
                ghosts: self.ghosts.shown(),
                sheets: &drawn.sheets,
                pixels_per_point,
            };
            self.renderer.render(target, &frame);
            self.drawn = Some(drawn);
        }
        *texture
    }

    /// Sends what a brush changed to the graphics card, or takes it back when the stroke
    /// was given up.
    fn show_strokes(&mut self, ed: &mut Editor) {
        let body = ed.sculpt.as_mut().map(|s| &mut s.body);
        let is_same = |old: &mut Arc<Evaluated>| body.as_ref().is_some_and(|b| Arc::ptr_eq(&b.on_card, old));
        if let Some(old) = self.patched.take_if(|old| !is_same(old)) {
            self.renderer.forget(&old);
            self.patches += 1;
        }
        let Some(body) = body else { return };
        if !body.changes.is_empty() {
            let (mesh, normals) = (body.sculptor.mesh(), body.sculptor.normals());
            self.renderer.patch(&body.on_card, mesh, normals, &body.changes);
            body.changes.clear();
            self.patched = Some(body.on_card.clone());
            self.patches += 1;
        }
        if !Arc::ptr_eq(&body.on_card, &body.shown) {
            // Pictures lie differently on the new shape.
            if body.shown.uvs.is_some() {
                self.renderer.forget(&body.on_card);
                self.patches += 1;
            } else {
                self.renderer.hand_over(&body.on_card, &body.shown);
            }
            body.on_card = body.shown.clone();
            self.patched = None;
        }
    }

    /// The same for the picture that is being painted.
    fn show_paint(&mut self, ed: &mut Editor) {
        let body = ed.painting.as_mut().map(|p| &mut p.body);
        let is_same = |(_, token): &mut (_, Arc<()>)| body.as_ref().is_some_and(|b| Arc::ptr_eq(&b.token, token));
        if let Some((old, _)) = self.painted.take_if(|old| !is_same(old)) {
            self.renderer.forget_picture(&old);
            self.patches += 1;
        }
        let Some(body) = body else { return };
        let shown = &mut body.on_card;
        if let Some(area) = shown.changes.take() {
            self.renderer.patch_picture(&shown.picture, body.painter.pixels(), area);
            self.painted = Some((shown.picture.clone(), body.token.clone()));
            self.patches += 1;
        }
        if !Arc::ptr_eq(&shown.picture, &body.picture) {
            // Another number means that other objects go on with the old picture.
            if shown.picture.id == body.picture.id {
                self.renderer.hand_over_picture(&shown.picture, &body.picture);
            } else {
                self.renderer.forget_picture(&shown.picture);
            }
            shown.picture = body.picture.clone();
            self.painted = None;
        }
    }

    fn resize(&mut self, size: [u32; 2]) {
        let device = &self.render_state.device;
        let target = Target::new(device, size);
        let mut egui_renderer = self.render_state.renderer.write();
        let filter = wgpu::FilterMode::Linear;
        let texture = match self.target.take() {
            Some((_, id)) => {
                egui_renderer.update_egui_texture_from_wgpu_texture(device, &target.sample_view, filter, id);
                id
            }
            None => egui_renderer.register_native_texture(device, &target.sample_view, filter),
        };
        self.target = Some((target, texture));
    }
}
