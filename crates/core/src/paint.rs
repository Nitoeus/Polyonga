//! Brush strokes on the picture of an object, for tools that name their places.

use crate::document::Document;
use crate::eval::Evaluator;
use crate::object::ObjectId;
use crate::texture::Unwrap;
use glam::Vec3;
use polyonga_geometry::paint::{Paint, PaintTool, Painter, Spot};
use polyonga_geometry::{Axis, Plane};

type Result<T = ()> = std::result::Result<T, String>;

/// One way of a brush over the surface, in world space.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintStroke {
    pub tool: PaintTool,
    pub color: [u8; 3],
    /// Places along the way. Each one is moved to the closest place of the surface.
    pub points: Vec<Vec3>,
    /// In meters.
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// From 0 to 1.
    pub softness: f32,
    /// Fills the whole object instead of the pieces at the points.
    pub everything: bool,
}

impl PaintStroke {
    fn check(&self) -> Result {
        let needs_place = !(self.tool == PaintTool::Fill && self.everything);
        if (self.points.is_empty() && needs_place) || !self.points.iter().all(|p| p.is_finite()) {
            return Err("a stroke needs at least one point".into());
        }
        if self.tool != PaintTool::Fill && !(self.radius.is_finite() && self.radius > 0.0) {
            return Err("the radius of a brush has to be larger than zero".into());
        }
        if ![self.strength, self.softness].iter().all(|v| (0.0..=1.0).contains(v)) {
            return Err("strength and softness go from 0 to 1".into());
        }
        Ok(())
    }

    fn run(&self, painter: &mut Painter, plane: Option<Plane>, to_local: impl Fn(Vec3) -> Vec3) -> Result {
        let Self { tool, color, radius, strength, softness, .. } = *self;
        let paint = Paint { tool, color, radius, strength, softness, plane };
        let spot = |p: Vec3| painter.closest(to_local(p)).ok_or("the mesh is empty");
        let first = if self.points.is_empty() { vec![Vec3::ZERO] } else { Vec::new() };
        let spots =
            self.points.iter().chain(&first).map(|&p| spot(p)).collect::<std::result::Result<Vec<Spot>, _>>()?;
        if tool == PaintTool::Fill {
            spots.iter().for_each(|s| painter.fill(&paint, s, self.everything));
        } else {
            painter.stroke(&paint, &spots[0], &spots[0]);
            spots.windows(2).for_each(|w| painter.stroke(&paint, &w[0], &w[1]));
        }
        painter.finish();
        Ok(())
    }
}

impl Document {
    /// Runs strokes over an object, on both sides of the middle with an axis.
    pub fn paint(
        &mut self,
        id: ObjectId,
        strokes: &[PaintStroke],
        symmetry: Option<Axis>,
        evaluator: &mut Evaluator,
    ) -> Result {
        for (i, stroke) in strokes.iter().enumerate() {
            stroke.check().map_err(|e| format!("stroke {}: {e}", i + 1))?;
        }
        self.begin_paint(id, Unwrap::default(), evaluator)?;
        let mesh = evaluator.object(self, id);
        let mut painter = self.painter(id, &mesh)?;
        let plane = symmetry.map(|axis| Plane::best(&mesh.mesh, axis));
        let to_local = self.world_matrix(id).inverse();
        for stroke in strokes {
            stroke.run(&mut painter, plane, |p| to_local.transform_point3(p))?;
        }
        self.set_paint(id, painter.pixels())
    }
}
