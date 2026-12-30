//! Paint brushes in the 3D view.

use super::overlay::Overlay;
use super::{View, mirror, sculpting};
use crate::painting::{Painting, Stroke};
use crate::theme::Theme;
use crate::widgets::AXIS_COLORS;
use eframe::egui::{CursorIcon, Pos2, Response, Ui};
use polyonga_core::Session;
use polyonga_core::geometry::paint::{PaintTool, Spot};
use polyonga_core::palette::Rgb;

/// Points on the screen between two looks at the surface below a stroke.
const STEP: f32 = 8.0;

pub fn update(
    ui: &Ui,
    response: &Response,
    view: &View,
    pos: Option<Pos2>,
    painting: &mut Painting,
    session: &mut Session,
) -> Result<(), String> {
    let (pressed, down, keys) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers));
    if painting.stroke.is_none() {
        painting.under = pos.filter(|_| response.contains_pointer()).and_then(|pos| painting.hit(view, pos));
    }
    let is_held = down && response.is_pointer_button_down_on();
    if painting.stroke.is_none() && is_held && keys.alt {
        painting.pick(session);
    } else if pressed && is_held {
        painting.begin(pos, keys.shift);
    } else if let Some(pos) = pos {
        painting.go_on(view, pos);
    }
    if painting.stroke.is_some() {
        painting.body.note_changes();
        if !down {
            painting.finish(session)?;
        }
    }
    if painting.under.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    Ok(())
}

impl Painting {
    fn hit(&self, view: &View, pos: Pos2) -> Option<Spot> {
        let (ray, to_local) = (view.ray(pos), self.body.world.inverse());
        self.body.painter.hit(to_local.transform_point3(ray.origin), to_local.transform_vector3(ray.dir))
    }

    /// Takes the color below the pointer: the paint, or the object where there is none.
    fn pick(&mut self, session: &Session) {
        let Some(spot) = &self.under else { return };
        let painter = &self.body.painter;
        let [r, g, b, alpha] = painter.color_at(spot);
        self.color = if alpha >= 128 {
            Rgb([r, g, b])
        } else {
            session.doc().palette.get(self.body.mesh.swatches[painter.face(spot)]).color
        };
    }

    fn begin(&mut self, pos: Option<Pos2>, everything: bool) {
        let (Some(spot), Some(pointer)) = (self.under, pos) else { return };
        let paint = self.paint();
        let is_fill = paint.tool == PaintTool::Fill;
        if is_fill {
            self.body.painter.fill(&paint, &spot, everything);
        } else {
            self.body.painter.stroke(&paint, &spot, &spot);
        }
        self.stroke = Some(Stroke { paint, last: Some(spot), pointer });
    }

    fn go_on(&mut self, view: &View, pos: Pos2) {
        let Some(Stroke { paint, mut last, pointer }) = self.stroke.take() else { return };
        // Filling is done with the first click.
        let is_brush = paint.tool != PaintTool::Fill;
        let count = if is_brush { ((pos - pointer).length() / STEP).ceil().min(64.0) as usize } else { 0 };
        for i in 1..=count {
            let spot = self.hit(view, pointer.lerp(pos, i as f32 / count as f32));
            if let Some(to) = &spot {
                // A way over a gap or to another part of the model would cut through it.
                let is_near = |from: &&Spot| self.body.is_near(from, to, paint.radius);
                self.body.painter.stroke(&paint, last.as_ref().filter(is_near).unwrap_or(to), to);
            }
            last = spot;
            self.under = spot.or(self.under);
        }
        self.stroke = Some(Stroke { paint, last, pointer: pos });
    }
}

impl crate::painting::Body {
    /// Whether the surface goes on from one place to the other, as far as a brush can tell.
    fn is_near(&self, from: &Spot, to: &Spot, radius: f32) -> bool {
        let way = self.world.transform_vector3(to.place - from.place);
        // Along the surface any way is fine; into the depth only as far as the brush is.
        let normal = self.world.inverse().transpose().transform_vector3(from.normal + to.normal);
        way.dot(normal.normalize_or_zero()).abs() <= radius * 2.0
    }
}

/// Rings around what the brush reaches, and the line of symmetry.
pub fn build(out: &mut Overlay, painting: &Painting, theme: &Theme) {
    let world = painting.body.world;
    if let Some(plane) = painting.symmetry {
        mirror::frame(out, plane, painting.body.mesh.mesh.bounds(), world);
    }
    let Some(Spot { place, normal, .. }) = painting.under else { return };
    // Filling has no size, so only the middle is marked.
    let radius = if painting.tool == PaintTool::Fill { 0.0 } else { painting.radius };
    if let Some(plane) = painting.symmetry {
        let axis = plane.axis.vec();
        let mirrored = normal - axis * (2.0 * axis.dot(normal));
        sculpting::ring(out, world, plane.mirror(place), mirrored, radius, AXIS_COLORS[plane.axis as usize]);
    }
    sculpting::ring(out, world, place, normal, radius, theme.accent);
}
