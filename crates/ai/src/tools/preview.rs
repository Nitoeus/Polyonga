use super::files::check_target;
use super::{ToolOutput, Toolbox};
use polyonga_core::geometry::Bounds;
use polyonga_core::paths::write_atomic;
use polyonga_core::{Document, Instance, ObjectId, Palette};
use polyonga_export::image::{Animation, Image};
use polyonga_render::picture::{Shot, TURNTABLE_FPS, TURNTABLE_SIZE, turntable_frames};
use polyonga_render::{Backdrop, Camera, Frame, Light, Projection, Renderer};
use serde::Deserialize;
use std::f32::consts::{FRAC_PI_2, PI};
use std::path::PathBuf;

/// One picture, or one of several on a sheet.
const SIZE: [u32; 2] = [768, 576];
const TILE: [u32; 2] = [512, 384];
const GAP: usize = 4;
const GAP_COLOR: [u8; 4] = [70, 76, 90, 255];
/// Shows the sides away from the sun as clearly as the others.
const FILL: f32 = 0.7;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderPreview {
    #[serde(default)]
    views: Vec<View>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    ids: Option<Vec<ObjectId>>,
    #[serde(default)]
    light: Light,
}

pub(super) const VIEWS: [&str; 8] = ["corner", "back_corner", "front", "back", "right", "left", "top", "bottom"];
pub(super) const MAX_VIEWS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum View {
    Corner,
    BackCorner,
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
}

impl View {
    /// Both corners show every side but the bottom; the straight views show proportions.
    const USUAL: [Self; 4] = [Self::Corner, Self::Front, Self::Right, Self::BackCorner];

    fn name(self) -> &'static str {
        match self {
            Self::Corner => "corner (front, right, top)",
            Self::BackCorner => "back_corner (back, left, top)",
            Self::Front => "front (from +z)",
            Self::Back => "back (from -z)",
            Self::Right => "right (from +x)",
            Self::Left => "left (from -x)",
            Self::Top => "top (front at the bottom)",
            Self::Bottom => "bottom",
        }
    }

    fn camera(self) -> Camera {
        let (yaw, pitch) = match self {
            Self::Corner => return Camera::default(),
            Self::BackCorner => {
                let corner = Camera::default();
                return Camera { yaw: corner.yaw + PI, ..corner };
            }
            Self::Front => (0.0, 0.0),
            Self::Back => (PI, 0.0),
            Self::Right => (FRAC_PI_2, 0.0),
            Self::Left => (-FRAC_PI_2, 0.0),
            Self::Top => (0.0, FRAC_PI_2),
            Self::Bottom => (0.0, -FRAC_PI_2),
        };
        Camera { yaw, pitch, projection: Projection::Orthographic, ..Camera::default() }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePicture {
    path: PathBuf,
    size: Option<u32>,
    /// Pictures side by side, evenly around the model.
    directions: Option<u32>,
    /// Makes an animation of the turning model instead.
    turn_seconds: Option<f32>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    #[serde(default)]
    opaque: bool,
    #[serde(default)]
    shadow: bool,
    #[serde(default)]
    light: Light,
    ids: Option<Vec<ObjectId>>,
    #[serde(default)]
    overwrite: bool,
}

const PAPER: [f32; 3] = [0.92, 0.93, 0.95];

fn camera(yaw: Option<f32>, pitch: Option<f32>) -> Camera {
    let mut camera = Camera::default();
    camera.yaw = yaw.map_or(camera.yaw, f32::to_radians);
    camera.pitch = pitch.map_or(camera.pitch, f32::to_radians).clamp(-1.55, 1.55);
    camera
}

impl Toolbox {
    pub(super) fn render_preview(&mut self, args: RenderPreview) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let instances = self.visible(&doc, args.ids.as_deref())?;
        if args.yaw.is_some() || args.pitch.is_some() {
            if !args.views.is_empty() {
                return Err("use either views or yaw and pitch".into());
            }
            let png = self.preview(&instances, None, &doc.palette, args.yaw, args.pitch, args.light)?;
            return Ok(ToolOutput { text: "Grid lines are 1 m apart.".into(), png: Some(png) });
        }
        let views = if args.views.is_empty() { &View::USUAL } else { &args.views[..] };
        let count = views.len();
        let size = if count == 1 { SIZE } else { TILE };
        let pictures = views.iter().map(|v| self.picture(&instances, None, &doc.palette, v.camera(), args.light, size));
        let pictures = pictures.collect::<Result<Vec<_>, _>>()?;
        let sheet = Image::sheet(&pictures, if count == 4 { 2 } else { 3 }, GAP, GAP_COLOR)?;
        let names: Vec<_> = views.iter().map(|v| v.name()).collect();
        let order = if count == 1 { "" } else { "Left to right, then down: " };
        let text = format!(
            "{order}{}. Each picture fits the model on its own. Grid lines are 1 m apart; straight views have no perspective.",
            names.join(", ")
        );
        Ok(ToolOutput { text, png: Some(sheet.to_png()?) })
    }

    /// Picture of some objects, as large as they or a larger area fit.
    pub(super) fn preview(
        &mut self,
        instances: &[Instance],
        area: Option<Bounds>,
        palette: &Palette,
        yaw: Option<f32>,
        pitch: Option<f32>,
        light: Light,
    ) -> Result<Vec<u8>, String> {
        self.picture(instances, area, palette, camera(yaw, pitch), light, SIZE)?.to_png()
    }

    fn picture(
        &mut self,
        instances: &[Instance],
        area: Option<Bounds>,
        palette: &Palette,
        mut camera: Camera,
        light: Light,
        size: [u32; 2],
    ) -> Result<Image, String> {
        let bounds = instances.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
        if bounds.is_empty() {
            return Err("there is nothing visible to render".into());
        }
        let points = instances.iter().flat_map(|i| i.mesh.mesh.positions.iter().map(|&p| i.world.transform_point3(p)));
        camera.fit(points.chain(area.into_iter().flat_map(Bounds::corners)), size[0] as f32 / size[1] as f32);
        let frame = Frame {
            camera,
            instances,
            palette,
            backdrop: Backdrop { color: Some(PAPER), grid: [0.55, 0.57, 0.65, 0.5], ground_shadow: 0.3 },
            light,
            fill: FILL,
            lines: &[],
            lines_on_top: &[],
            ghosts: &[],
            sheets: &[],
            pixels_per_point: 1.0,
        };
        let rgba = self.renderer()?.render_image(size, &frame)?;
        Ok(Image { width: size[0], height: size[1], rgba })
    }

    pub(super) fn save_picture(&mut self, args: SavePicture) -> Result<ToolOutput, String> {
        if args.path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("png")) {
            return Err("the file name must end in .png".into());
        }
        check_target(&args.path, args.overwrite)?;
        let directions = args.directions.unwrap_or(1);
        if args.turn_seconds.is_some() && directions != 1 {
            return Err("use either directions or turn_seconds".into());
        }
        let largest = if args.turn_seconds.is_some() { TURNTABLE_SIZE } else { 2048 };
        let size = args.size.unwrap_or(512);
        if !(16..=largest).contains(&size) || !(1..=16).contains(&directions) {
            return Err(format!("size goes from 16 to {largest} and directions from 1 to 16"));
        }
        let doc = self.session.lock().doc().clone();
        let instances = self.visible(&doc, args.ids.as_deref())?;
        let color = args.opaque.then_some(PAPER);
        let shot = Shot { camera: camera(args.yaw, args.pitch), size, color, shadow: args.shadow, light: args.light };
        let cameras = shot.around(&instances, args.turn_seconds.map_or(directions, turntable_frames))?;
        let count = cameras.len();
        let renderer = self.renderer()?;
        let mut pictures = cameras.into_iter().map(|c| shot.take(renderer, c, &instances, &doc.palette));
        let png = if args.turn_seconds.is_some() {
            let mut file = Animation::new([size; 2], count as u32, TURNTABLE_FPS)?;
            pictures.try_for_each(|rgba| file.add(&rgba?))?;
            file.finish()?
        } else {
            let images = pictures.map(|rgba| Ok(Image { width: size, height: size, rgba: rgba? }));
            Image::strip(&images.collect::<Result<Vec<_>, String>>()?)?.to_png()?
        };
        write_atomic(&args.path, &png)?;
        Ok(ToolOutput::text(format!("saved {count} picture(s) to {}", args.path.display())))
    }

    /// What can be seen of the whole model or of some objects.
    pub(super) fn visible(&mut self, doc: &Document, ids: Option<&[ObjectId]>) -> Result<Vec<Instance>, String> {
        let mut instances = self.evaluator.scene(doc);
        instances.retain(|i| !i.is_operand);
        if let Some(ids) = ids {
            ids.iter().try_for_each(|&id| doc.require(id).map(|_| ()))?;
            let wanted: Vec<_> = ids.iter().flat_map(|&id| doc.subtree(id)).collect();
            instances.retain(|i| wanted.contains(&i.id));
        }
        Ok(instances)
    }

    fn renderer(&mut self) -> Result<&mut Renderer, String> {
        match &mut self.renderer {
            Some(renderer) => Ok(renderer),
            empty => Ok(empty.insert((self.create_renderer)()?)),
        }
    }
}
