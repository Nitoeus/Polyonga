//! Exports the model as a PNG picture, as a strip of sprites from several directions or as
//! an animated PNG of the turning model.

use crate::dialogs::footer;
use crate::editor::Editor;
use crate::files::FileTask;
use crate::panels::light_choice;
use crate::theme::{GAP, to_array};
use crate::widgets::{check, number, primary_button, row, tabs};
use eframe::egui::{self, ColorImage, ProgressBar, TextureHandle, TextureOptions, Ui, vec2};
use polyonga_core::{Instance, Palette, Session};
use polyonga_export::image::{Animation, Image};
use polyonga_render::picture::{Shot, TURNTABLE_FPS, TURNTABLE_SIZE, turntable_frames};
use polyonga_render::{Camera, Light, Projection, Renderer};
use std::time::{Duration, Instant};

const PREVIEW: u32 = 256;
const DIRECTIONS: [u32; 4] = [1, 4, 8, 16];
/// Time for pictures of the turntable before the window is drawn again.
const BUDGET: Duration = Duration::from_millis(30);

#[derive(Clone, Copy, PartialEq)]
struct Options {
    camera: Camera,
    size: u32,
    directions: u32,
    transparent: bool,
    shadow: bool,
    light: Light,
    turns: bool,
    /// Time of a full turn.
    seconds: f32,
}

/// A turntable that is being written, one picture after the other.
struct Turning {
    shot: Shot,
    cameras: Vec<Camera>,
    instances: Vec<Instance>,
    palette: Palette,
    file: Animation,
    done: usize,
}

pub struct PictureDialog {
    options: Options,
    preview: Option<(Options, u64, TextureHandle)>,
    turning: Option<Turning>,
}

impl PictureDialog {
    pub fn new(camera: Camera, light: Light) -> Self {
        let (size, directions, seconds) = (512, 1, 4.0);
        let options =
            Options { camera, size, directions, transparent: true, shadow: false, light, turns: false, seconds };
        Self { options, preview: None, turning: None }
    }

    /// Starts with an animation of the turning model.
    pub fn turntable(camera: Camera, light: Light) -> Self {
        let mut dialog = Self::new(camera, light);
        dialog.options.turns = true;
        dialog
    }

    pub fn show(&mut self, ui: &mut Ui, ed: &mut Editor, session: &Session, renderer: &mut Renderer) -> bool {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        ui.heading(i18n.t("action.picture").trim_end_matches('…'));
        ui.add_space(4.0);
        self.update_preview(ui, ed, session, renderer);
        let mut open = true;
        ui.add_enabled_ui(self.turning.is_none(), |ui| {
            let kinds = [(false, i18n.t("picture.still")), (true, i18n.t("picture.turntable"))];
            tabs(ui, &theme, &mut self.options.turns, &kinds);
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                self.picture(ui, ed);
                ui.add_space(GAP);
                ui.vertical(|ui| self.settings(ui, ed));
            });
        });
        if let Some(turning) = &self.turning {
            ui.add_space(4.0);
            let part = turning.done as f32 / turning.cameras.len() as f32;
            ui.add(ProgressBar::new(part).fill(theme.accent).desired_height(8.0));
        }
        footer(ui, |ui| {
            ui.add_enabled_ui(self.preview.is_some() && self.turning.is_none(), |ui| {
                if !primary_button(ui, &theme, i18n.t("action.save")).clicked() {
                    return;
                }
                if self.options.turns {
                    let turning = self.begin(ed, session);
                    self.turning = ed.report(turning);
                    return;
                }
                let png = self.png(ed, session, renderer);
                if let Some(png) = ed.report(png) {
                    ed.files.push(FileTask::SavePicture(png));
                    open = false;
                }
            });
            open &= !ui.button(i18n.t("action.cancel")).clicked();
        });
        open && self.go_on(ui, ed, renderer)
    }

    fn picture(&self, ui: &mut Ui, ed: &Editor) {
        egui::Frame::new().fill(ed.theme().sunken).corner_radius(8).show(ui, |ui| match &self.preview {
            Some((_, _, texture)) => {
                ui.add(egui::Image::new(texture).fit_to_exact_size(vec2(240.0, 240.0)));
            }
            None => {
                ui.allocate_ui(vec2(240.0, 240.0), |ui| {
                    ui.centered_and_justified(|ui| ui.label(ed.i18n().t("picture.empty")))
                });
            }
        });
    }

    fn settings(&mut self, ui: &mut Ui, ed: &Editor) {
        let (i18n, theme) = (ed.i18n(), ed.theme());
        let options = &mut self.options;
        let largest = if options.turns { TURNTABLE_SIZE } else { 4096 };
        options.size = options.size.min(largest);
        number(ui, i18n.t("picture.size"), &mut options.size, 4.0, 16..=largest);
        if options.turns {
            number(ui, i18n.t("picture.seconds"), &mut options.seconds, 0.05, 1.0..=20.0);
        } else {
            row(ui, i18n.t("picture.directions"), |ui| {
                let labels = DIRECTIONS.map(|count| count.to_string());
                let items: Vec<_> = DIRECTIONS.into_iter().zip(labels.iter().map(String::as_str)).collect();
                tabs(ui, &theme, &mut options.directions, &items);
            });
        }
        let (mut yaw, mut pitch) = (options.camera.yaw.to_degrees(), options.camera.pitch.to_degrees());
        if number(ui, i18n.t("picture.yaw"), &mut yaw, 1.0, -360.0..=360.0) {
            options.camera.yaw = yaw.to_radians();
        }
        if number(ui, i18n.t("picture.pitch"), &mut pitch, 1.0, -88.0..=88.0) {
            options.camera.pitch = pitch.to_radians();
        }
        row(ui, i18n.t("light.title"), |ui| light_choice(ui, i18n, &mut options.light, 160.0));
        let mut flat = options.camera.projection == Projection::Orthographic;
        check(ui, &theme, &mut flat, i18n.t("view.orthographic"));
        options.camera.projection = if flat { Projection::Orthographic } else { Projection::Perspective };
        check(ui, &theme, &mut options.transparent, i18n.t("picture.transparent"));
        check(ui, &theme, &mut options.shadow, i18n.t("picture.shadow"));
    }

    fn shot(&self, ed: &Editor) -> Shot {
        let Options { camera, size, transparent, shadow, light, .. } = self.options;
        Shot { camera, size, color: (!transparent).then(|| to_array(ed.theme().sky)), shadow, light }
    }

    fn update_preview(&mut self, ui: &Ui, ed: &mut Editor, session: &Session, renderer: &mut Renderer) {
        let same = |(options, revision, _): &(Options, u64, TextureHandle)| {
            *options == self.options && *revision == session.revision()
        };
        if self.preview.as_ref().is_some_and(same) || ed.model_bounds(session).is_empty() {
            return;
        }
        let images = render(&Shot { size: PREVIEW, ..self.shot(ed) }, 1, ed, session, renderer);
        if let Some(images) = ed.report(images) {
            let size = [images[0].width as usize, images[0].height as usize];
            let pixels = ColorImage::from_rgba_unmultiplied(size, &images[0].rgba);
            let texture = ui.ctx().load_texture("picture", pixels, TextureOptions::LINEAR);
            self.preview = Some((self.options, session.revision(), texture));
        }
    }

    /// The whole file at once.
    pub fn png(&self, ed: &mut Editor, session: &Session, renderer: &mut Renderer) -> Result<Vec<u8>, String> {
        if self.options.turns {
            let mut turning = self.begin(ed, session)?;
            while !turning.is_done() {
                turning.add_pictures(renderer)?;
            }
            return turning.file.finish();
        }
        let images = render(&self.shot(ed), self.options.directions, ed, session, renderer)?;
        Image::strip(&images)?.to_png()
    }

    pub fn set_directions(&mut self, directions: u32, size: u32) {
        self.options.directions = directions;
        self.options.size = size;
    }

    /// Later changes to the project do not show up in the file.
    fn begin(&self, ed: &mut Editor, session: &Session) -> Result<Turning, String> {
        let shot = self.shot(ed);
        let instances = visible(ed, session);
        let cameras = shot.around(&instances, turntable_frames(self.options.seconds))?;
        let file = Animation::new([shot.size; 2], cameras.len() as u32, TURNTABLE_FPS)?;
        Ok(Turning { shot, cameras, instances, palette: session.doc().palette.clone(), file, done: 0 })
    }

    /// Adds some pictures to the turntable. Returns whether the dialog stays open.
    fn go_on(&mut self, ui: &Ui, ed: &mut Editor, renderer: &mut Renderer) -> bool {
        let Some(turning) = &mut self.turning else { return true };
        ui.ctx().request_repaint();
        let result = turning.add_pictures(renderer);
        if ed.report(result).is_none() {
            self.turning = None;
            return true;
        }
        let Some(finished) = self.turning.take_if(|t| t.is_done()) else { return true };
        let Some(png) = ed.report(finished.file.finish()) else { return true };
        ed.files.push(FileTask::SavePicture(png));
        false
    }
}

impl Turning {
    fn is_done(&self) -> bool {
        self.done == self.cameras.len()
    }

    fn add_pictures(&mut self, renderer: &mut Renderer) -> Result<(), String> {
        let start = Instant::now();
        while let Some(&camera) = self.cameras.get(self.done) {
            self.file.add(&self.shot.take(renderer, camera, &self.instances, &self.palette)?)?;
            self.done += 1;
            if start.elapsed() > BUDGET {
                break;
            }
        }
        Ok(())
    }
}

fn visible(ed: &mut Editor, session: &Session) -> Vec<Instance> {
    // Always in its pose, also while its bones are placed.
    ed.evaluator.scene(&session.doc().at_rest()).into_iter().filter(|i| !i.is_operand).collect()
}

/// One image per direction.
fn render(
    shot: &Shot,
    directions: u32,
    ed: &mut Editor,
    session: &Session,
    renderer: &mut Renderer,
) -> Result<Vec<Image>, String> {
    let instances = visible(ed, session);
    let images = shot.around(&instances, directions)?.into_iter().map(|camera| {
        let rgba = shot.take(renderer, camera, &instances, &session.doc().palette)?;
        Ok(Image { width: shot.size, height: shot.size, rgba })
    });
    images.collect()
}
