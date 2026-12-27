use super::{ToolOutput, Toolbox};
use polyonga_core::ObjectId;
use polyonga_core::geometry::Bounds;
use polyonga_export::image::Image;
use polyonga_render::{Backdrop, Camera, Frame};
use serde::Deserialize;

const SIZE: [u32; 2] = [768, 576];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderPreview {
    yaw: Option<f32>,
    pitch: Option<f32>,
    ids: Option<Vec<ObjectId>>,
}

impl Toolbox {
    pub(super) fn render_preview(&mut self, args: RenderPreview) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let mut instances = self.evaluator.scene(&doc);
        instances.retain(|i| !i.is_operand);
        if let Some(ids) = &args.ids {
            for &id in ids {
                doc.require(id)?;
            }
            let wanted: Vec<_> = ids.iter().flat_map(|&id| doc.subtree(id)).collect();
            instances.retain(|i| wanted.contains(&i.id));
        }
        let bounds = instances.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
        if bounds.is_empty() {
            return Err("there is nothing visible to render".into());
        }
        let mut camera = Camera::default();
        camera.yaw = args.yaw.map_or(camera.yaw, f32::to_radians);
        camera.pitch = args.pitch.map_or(camera.pitch, f32::to_radians).clamp(-1.55, 1.55);
        camera.frame(bounds, SIZE[0] as f32 / SIZE[1] as f32);
        let frame = Frame {
            camera,
            instances: &instances,
            palette: &doc.palette,
            backdrop: Backdrop { color: Some([0.92, 0.93, 0.95]), grid: [0.55, 0.57, 0.65, 0.5], ground_shadow: 0.3 },
            lines: &[],
            lines_on_top: &[],
            pixels_per_point: 1.0,
        };
        let renderer = match &mut self.renderer {
            Some(renderer) => renderer,
            empty => empty.insert((self.create_renderer)()?),
        };
        let rgba = renderer.render_image(SIZE, &frame)?;
        let image = Image { width: SIZE[0], height: SIZE[1], rgba };
        Ok(ToolOutput { text: "Grid lines are 1 m apart.".into(), png: Some(image.to_png()?) })
    }
}
