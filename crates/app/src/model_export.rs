//! Window for GLB and FBX files, with a look at everything that ends up in them.

use crate::dialogs::footer;
use crate::editor::Editor;
use crate::files::FileTask;
use crate::i18n::I18n;
use crate::theme::{GAP, line_color};
use crate::widgets::{check, number, primary_button, row, tabs};
use eframe::egui::{self, ColorImage, RichText, TextureHandle, TextureOptions, Ui, vec2};
use polyonga_core::geometry::topology::unique_edges;
use polyonga_core::{ObjectId, Session};
use polyonga_export::{Collision, Engine, Format, MAX_LEVELS, Options, Package, Pivot, Summary};
use polyonga_render::picture::Shot;
use polyonga_render::{Backdrop, Camera, Frame, Light, Line, Renderer};

/// Side of the preview in points.
const PREVIEW: f32 = 260.0;

/// What the preview shows.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Level(usize),
    Bodies,
}

/// What a package depends on.
#[derive(Clone, PartialEq)]
struct Input {
    options: Options,
    ids: Option<Vec<ObjectId>>,
    revision: u64,
}

pub struct ModelDialog {
    format: Format,
    camera: Camera,
    light: Light,
    only_selected: bool,
    look: Look,
    package: Option<(Input, Result<Package, String>)>,
    picture: Option<(Look, TextureHandle)>,
}

impl ModelDialog {
    pub fn new(format: Format, camera: Camera, light: Light, only_selected: bool) -> Self {
        Self { format, camera, light, only_selected, look: Look::Level(0), package: None, picture: None }
    }

    /// The files as they would be written now.
    pub fn package(&self) -> Option<&Package> {
        self.package.as_ref()?.1.as_ref().ok()
    }

    /// Returns whether the window stays open.
    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, session: &Session, renderer: &mut Renderer) -> bool {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let (title, hints) = texts(self.format);
        ui.heading(i18n.t(title));
        ui.add_space(4.0);
        let mut engine = ed.settings.export.engine;
        tabs(ui, &theme, &mut engine, &Engine::ALL.map(|e| (e, i18n.sub("export", e.id()))));
        if engine != ed.settings.export.engine {
            let skeleton = ed.settings.export.skeleton;
            ed.settings.export = Options { skeleton, ..Options::preset(engine) };
        }
        ui.add_space(4.0);
        self.update(ui, ed, session);
        self.draw(ui, ed, renderer);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(PREVIEW);
                self.preview(ui, ed);
            });
            ui.add_space(GAP);
            ui.vertical(|ui| self.settings(ui, ed, session));
        });
        ui.label(RichText::new(i18n.t(hints[engine as usize])).small().weak());
        let mut open = true;
        footer(ui, |ui| {
            let is_ready = self.package().is_some();
            let save = ui.add_enabled_ui(is_ready, |ui| primary_button(ui, &theme, i18n.t("action.save"))).inner;
            if save.clicked()
                && let Some((_, Ok(package))) = self.package.take()
            {
                ed.files.push(FileTask::SaveModel(self.format, Box::new(package)));
                open = false;
            }
            open &= !ui.button(i18n.t("action.cancel")).clicked();
        });
        open
    }

    fn settings(&mut self, ui: &mut Ui, ed: &mut Editor, session: &Session) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let options = &mut ed.settings.export;
        check(ui, &theme, &mut options.merge, i18n.t("export.merge"));
        if session.doc().objects().iter().any(|o| o.rig.is_some()) {
            check(ui, &theme, &mut options.skeleton, i18n.t("export.skeleton"))
                .on_hover_text(i18n.t("export.skeleton_hint"));
        }
        if !session.selection.is_empty() {
            check(ui, &theme, &mut self.only_selected, i18n.t("export.selected"));
        }
        ui.add_space(4.0);
        row(ui, i18n.t("export.pivot"), |ui| {
            tabs(ui, &theme, &mut options.pivot, &Pivot::ALL.map(|p| (p, i18n.sub("export", p.id()))));
        });
        number(ui, i18n.t("export.scale"), &mut options.scale, 0.01, 0.001..=1000.0);
        row(ui, i18n.t("export.levels"), |ui| {
            let labels: Vec<String> = (0..=MAX_LEVELS).map(|n| n.to_string()).collect();
            let items: Vec<(u32, &str)> = (0..).zip(labels.iter().map(String::as_str)).collect();
            tabs(ui, &theme, &mut options.levels, &items);
        });
        row(ui, i18n.t("export.collision"), |ui| {
            tabs(ui, &theme, &mut options.collision, &Collision::ALL.map(|c| (c, i18n.sub("export", c.id()))));
        });
        if options.merge && options.collision != Collision::None {
            check(ui, &theme, &mut options.collision_parts, i18n.t("export.collision_parts"));
        }
        ui.add_space(4.0);
        match self.package.as_ref().map(|p| &p.1) {
            Some(Ok(package)) => facts(ui, i18n, &package.summary()),
            Some(Err(e)) => {
                ui.label(RichText::new(i18n.error(e)).color(theme.danger));
            }
            None => {}
        }
    }

    /// Buttons for what can be looked at, and its picture.
    fn preview(&mut self, ui: &mut Ui, ed: &Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        egui::Frame::new().fill(theme.sunken).corner_radius(8).show(ui, |ui| match &self.picture {
            Some((_, texture)) => {
                ui.add(egui::Image::new(texture).fit_to_exact_size(vec2(PREVIEW, PREVIEW)));
            }
            None => {
                ui.allocate_ui(vec2(PREVIEW, PREVIEW), |ui| {
                    ui.centered_and_justified(|ui| ui.label(i18n.t("picture.empty")))
                });
            }
        });
        let Some(package) = self.package() else { return };
        let far: Vec<String> = (1..package.levels.len()).map(|i| format!("LOD{i}")).collect();
        let mut items = vec![(Look::Level(0), i18n.t("export.model"))];
        items.extend(far.iter().enumerate().map(|(i, name)| (Look::Level(i + 1), name.as_str())));
        if !package.bodies.is_empty() {
            items.push((Look::Bodies, i18n.t("export.collision")));
        }
        if items.len() > 1 {
            tabs(ui, &theme, &mut self.look, &items);
        }
    }

    /// Prepares the files again after something changed.
    fn update(&mut self, ui: &Ui, ed: &Editor, session: &Session) {
        let ids = (self.only_selected && !session.selection.is_empty()).then(|| session.selection.clone());
        let input = Input { options: ed.settings.export, ids, revision: session.revision() };
        // Large models take a moment, so numbers are only used when they are let go.
        let is_dragging = ui.input(|i| i.pointer.any_down());
        if self.package.as_ref().is_some_and(|(known, _)| *known == input || is_dragging) {
            return;
        }
        let package = Package::new(session.doc(), input.ids.as_deref(), input.options);
        self.package = Some((input, package));
        self.picture = None;
        let is_there = match (self.look, self.package()) {
            (Look::Level(i), Some(package)) => i < package.levels.len(),
            (Look::Bodies, Some(package)) => !package.bodies.is_empty(),
            (_, None) => false,
        };
        if !is_there {
            self.look = Look::Level(0);
        }
    }

    fn draw(&mut self, ui: &Ui, ed: &mut Editor, renderer: &mut Renderer) {
        if self.picture.as_ref().is_some_and(|(look, _)| *look == self.look) {
            return;
        }
        let Some(package) = self.package() else { return };
        let size = (PREVIEW * ui.ctx().pixels_per_point()).round() as u32;
        let accent = ed.theme().accent;
        let pixels = paint(package, self.look, self.camera, self.light, size, accent, renderer);
        if let Some(rgba) = ed.report(pixels) {
            let image = ColorImage::from_rgba_unmultiplied([size as usize; 2], &rgba);
            let texture = ui.ctx().load_texture("model", image, TextureOptions::LINEAR);
            self.picture = Some((self.look, texture));
        }
    }
}

/// Keys of the title and of what to know about every engine.
fn texts(format: Format) -> (&'static str, [&'static str; 4]) {
    if format == Format::Fbx {
        let hints = ["export.fbx_any_hint", "export.fbx_unity_hint", "export.fbx_unreal_hint", "export.fbx_godot_hint"];
        return ("export.fbx_title", hints);
    }
    ("export.title", ["export.any_hint", "export.unity_hint", "export.unreal_hint", "export.godot_hint"])
}

/// All pictures show the same place, so that the versions can be compared.
fn paint(
    package: &Package,
    look: Look,
    camera: Camera,
    light: Light,
    size: u32,
    accent: egui::Color32,
    renderer: &mut Renderer,
) -> Result<Vec<u8>, String> {
    let shot = Shot { camera, size, color: None, shadow: false, light };
    let camera = shot.around(&package.levels[0].instances(), 1)?[0];
    let level = if let Look::Level(i) = look { i } else { 0 };
    let mut lines = Vec::new();
    for body in package.bodies.iter().filter(|_| look == Look::Bodies) {
        let at = |v: u32| body.world.transform_point3(body.mesh.positions[v as usize]);
        let line = |(a, c): (u32, u32)| Line { a: at(a), b: at(c), color: line_color(accent, 0.9), width: 1.5 };
        lines.extend(unique_edges(&body.mesh).into_iter().map(line));
    }
    let frame = Frame {
        camera,
        instances: &package.levels[level].instances(),
        palette: package.palette(),
        backdrop: Backdrop::TRANSPARENT,
        light,
        fill: 0.0,
        lines: &[],
        lines_on_top: &lines,
        ghosts: &[],
        sheets: &[],
        pixels_per_point: 1.0,
    };
    renderer.render_image([size; 2], &frame)
}

/// What is in the files, in numbers.
fn facts(ui: &mut Ui, i18n: I18n, summary: &Summary) {
    let mut line = |count: String, key: &str| {
        ui.label(RichText::new(format!("{}: {count}", i18n.t(key))).small().weak());
    };
    let levels = std::iter::once(&summary.triangles).chain(&summary.levels);
    let triangles: Vec<String> = levels.map(|&n| i18n.number(n)).collect();
    line(triangles.join(" · "), "export.triangles");
    if summary.bones > 0 {
        line(summary.bones.to_string(), "export.bones");
    }
    if summary.clips > 0 {
        line(summary.clips.to_string(), "export.clips");
    }
    if summary.bodies > 0 {
        line(summary.bodies.to_string(), "export.bodies");
    }
}
