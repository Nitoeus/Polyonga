//! Exports the model as a PNG picture or as a strip of sprites from several directions.

use crate::dialogs::footer;
use crate::editor::Editor;
use crate::files::FileTask;
use crate::theme::{GAP, to_array};
use crate::widgets::{check, number, primary_button, row, tabs};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Ui, vec2};
use polyonga_core::geometry::Bounds;
use polyonga_core::{Instance, Session};
use polyonga_export::image::Image;
use polyonga_render::{Backdrop, Camera, Frame, Projection, Renderer};

const PREVIEW: u32 = 256;
const DIRECTIONS: [u32; 4] = [1, 4, 8, 16];

#[derive(Clone, Copy, PartialEq)]
struct Options {
    camera: Camera,
    size: u32,
    directions: u32,
    transparent: bool,
    shadow: bool,
}

pub struct PictureDialog {
    options: Options,
    preview: Option<(Options, u64, TextureHandle)>,
}

impl PictureDialog {
    pub fn new(camera: Camera) -> Self {
        let options = Options { camera, size: 512, directions: 1, transparent: true, shadow: false };
        Self { options, preview: None }
    }

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, session: &Session, renderer: &mut Renderer) -> bool {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.heading(i18n.t("action.picture").trim_end_matches('…'));
        ui.add_space(4.0);
        self.update_preview(ui, ed, session, renderer);
        let mut open = true;
        ui.horizontal_top(|ui| {
            egui::Frame::new().fill(theme.sunken).corner_radius(8).show(ui, |ui| match &self.preview {
                Some((_, _, texture)) => {
                    ui.add(egui::Image::new(texture).fit_to_exact_size(vec2(240.0, 240.0)));
                }
                None => {
                    ui.allocate_ui(vec2(240.0, 240.0), |ui| {
                        ui.centered_and_justified(|ui| ui.label(i18n.t("picture.empty")))
                    });
                }
            });
            ui.add_space(GAP);
            ui.vertical(|ui| {
                let options = &mut self.options;
                number(ui, i18n.t("picture.size"), &mut options.size, 4.0, 16..=4096);
                row(ui, i18n.t("picture.directions"), |ui| {
                    let labels = DIRECTIONS.map(|count| count.to_string());
                    let items: Vec<_> = DIRECTIONS.into_iter().zip(labels.iter().map(String::as_str)).collect();
                    tabs(ui, &theme, &mut options.directions, &items);
                });
                let (mut yaw, mut pitch) = (options.camera.yaw.to_degrees(), options.camera.pitch.to_degrees());
                if number(ui, i18n.t("picture.yaw"), &mut yaw, 1.0, -360.0..=360.0) {
                    options.camera.yaw = yaw.to_radians();
                }
                if number(ui, i18n.t("picture.pitch"), &mut pitch, 1.0, -88.0..=88.0) {
                    options.camera.pitch = pitch.to_radians();
                }
                let mut flat = options.camera.projection == Projection::Orthographic;
                check(ui, &theme, &mut flat, i18n.t("view.orthographic"));
                options.camera.projection = if flat { Projection::Orthographic } else { Projection::Perspective };
                check(ui, &theme, &mut options.transparent, i18n.t("picture.transparent"));
                check(ui, &theme, &mut options.shadow, i18n.t("picture.shadow"));
            });
        });
        footer(ui, |ui| {
            ui.add_enabled_ui(self.preview.is_some(), |ui| {
                if primary_button(ui, &theme, i18n.t("action.save")).clicked() {
                    let png = self.png(ed, session, renderer);
                    if let Some(png) = ed.report(png) {
                        ed.files.push(FileTask::SavePicture(png));
                        open = false;
                    }
                }
            });
            open &= !ui.button(i18n.t("action.cancel")).clicked();
        });
        open
    }

    fn update_preview(&mut self, ui: &Ui, ed: &mut Editor, session: &Session, renderer: &mut Renderer) {
        let same = |(options, revision, _): &(Options, u64, TextureHandle)| {
            *options == self.options && *revision == session.revision()
        };
        if self.preview.as_ref().is_some_and(same) || ed.model_bounds(session).is_empty() {
            return;
        }
        let image = render(&Options { size: PREVIEW, directions: 1, ..self.options }, ed, session, renderer);
        if let Some(images) = ed.report(image) {
            let size = [images[0].width as usize, images[0].height as usize];
            let pixels = ColorImage::from_rgba_unmultiplied(size, &images[0].rgba);
            let texture = ui.ctx().load_texture("picture", pixels, TextureOptions::LINEAR);
            self.preview = Some((self.options, session.revision(), texture));
        }
    }

    pub fn png(&self, ed: &mut Editor, session: &Session, renderer: &mut Renderer) -> Result<Vec<u8>, String> {
        let images = render(&self.options, ed, session, renderer)?;
        Image::strip(&images)?.to_png()
    }

    pub fn set_directions(&mut self, directions: u32, size: u32) {
        self.options.directions = directions;
        self.options.size = size;
    }
}

/// One image per direction. All of them use the same scale, so sprites do not jump.
fn render(
    options: &Options,
    ed: &mut Editor,
    session: &Session,
    renderer: &mut Renderer,
) -> Result<Vec<Image>, String> {
    let instances: Vec<Instance> = ed.scene(session).iter().filter(|i| !i.is_operand).cloned().collect();
    let bounds = instances.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
    if bounds.is_empty() {
        return Err("there is nothing to show".into());
    }
    let cameras: Vec<Camera> = (0..options.directions)
        .map(|i| {
            let mut camera = options.camera;
            camera.yaw += i as f32 / options.directions as f32 * std::f32::consts::TAU;
            camera.frame(bounds, 1.0);
            camera
        })
        .collect();
    let distance = cameras.iter().map(|c| c.distance).fold(0.0, f32::max);
    let backdrop = Backdrop {
        color: (!options.transparent).then(|| to_array(ed.theme().sky)),
        ground_shadow: if options.shadow { 0.3 } else { 0.0 },
        ..Backdrop::TRANSPARENT
    };
    let images = cameras.into_iter().map(|camera| {
        let frame = Frame {
            camera: Camera { distance, ..camera },
            instances: &instances,
            palette: &session.doc().palette,
            backdrop,
            lines: &[],
            lines_on_top: &[],
            pixels_per_point: 1.0,
        };
        let rgba = renderer.render_image([options.size; 2], &frame)?;
        Ok(Image { width: options.size, height: options.size, rgba })
    });
    images.collect()
}
