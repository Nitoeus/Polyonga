//! Shaping plain meshes with brushes and giving them an even surface.

use crate::document::Document;
use crate::eval::MAX_FACES;
use crate::object::ObjectId;
use glam::Vec3;
use polyonga_geometry::remesh::remesh;
use polyonga_geometry::sculpt::Settings;
use polyonga_geometry::{Axis, Brush, Mesh, Plane, Sculptor, Shape};
use serde::Deserialize;

type Result<T = ()> = std::result::Result<T, String>;

const NOT_PLAIN: &str = "the object has to be turned into a mesh first";

/// One way of a brush over the surface, in world space.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub brush: Brush,
    /// Places along the way. Each one is moved to the closest place of the surface.
    pub points: Vec<Vec3>,
    /// In meters.
    pub radius: f32,
    /// From 0 to 1.
    #[serde(default = "half")]
    pub strength: f32,
    /// Does the opposite.
    #[serde(default)]
    pub invert: bool,
    /// How far the grab brush pulls what it took at the first point.
    #[serde(default)]
    pub offset: Vec3,
}

fn half() -> f32 {
    0.5
}

impl Stroke {
    fn check(&self) -> Result {
        if self.points.is_empty() || !self.points.iter().all(|p| p.is_finite()) {
            return Err("a stroke needs at least one point".into());
        }
        if !(self.radius.is_finite() && self.radius > 0.0) {
            return Err("the radius of a brush has to be larger than zero".into());
        }
        if !(0.0..=1.0).contains(&self.strength) || !self.offset.is_finite() {
            return Err("the strength of a brush goes from 0 to 1".into());
        }
        Ok(())
    }
}

impl Document {
    /// Mesh of an object without modifiers, which is what brushes can shape.
    pub fn plain_mesh(&self, id: ObjectId) -> Option<&Mesh> {
        let object = self.get(id).filter(|o| o.modifiers.is_empty() && !o.centered)?;
        if let Some(Shape::Mesh(mesh)) = &object.shape { Some(mesh) } else { None }
    }

    /// Real length of one unit along each axis of an object.
    pub fn unit_lengths(&self, id: ObjectId) -> Vec3 {
        let world = self.world_matrix(id);
        let length = |axis: Vec3| world.transform_vector3(axis).length().max(1e-6);
        Vec3::new(length(Vec3::X), length(Vec3::Y), length(Vec3::Z))
    }

    /// Covers a plain mesh with even quads that are about `detail` meters long.
    pub fn remesh(&mut self, id: ObjectId, detail: f32) -> Result {
        let unit = self.unit_lengths(id);
        let mut mesh = self.plain_mesh(id).ok_or(NOT_PLAIN)?.clone();
        mesh.positions.iter_mut().for_each(|p| *p *= unit);
        let mut even = remesh(&mesh, detail)?;
        if even.faces.len() > MAX_FACES {
            return Err("the detail is too fine for an object of this size".into());
        }
        even.positions.iter_mut().for_each(|p| *p /= unit);
        self.get_mut(id)?.shape = Some(Shape::Mesh(even.into()));
        Ok(())
    }

    /// Runs brush strokes over a plain mesh, on both sides of the middle with an axis.
    pub fn sculpt(&mut self, id: ObjectId, strokes: &[Stroke], symmetry: Option<Axis>) -> Result {
        let mesh = self.plain_mesh(id).ok_or(NOT_PLAIN)?.clone();
        let plane = symmetry.map(|axis| Plane::best(&mesh, axis));
        let to_local = self.world_matrix(id).inverse();
        let mut sculptor = Sculptor::new(mesh, self.unit_lengths(id), 0.0);
        for (i, stroke) in strokes.iter().enumerate() {
            stroke.check().map_err(|e| format!("stroke {}: {e}", i + 1))?;
            let Stroke { brush, radius, strength, invert, .. } = *stroke;
            let settings = Settings { brush, radius, strength, invert, plane };
            let on_surface = |s: &Sculptor, p: Vec3| s.closest(to_local.transform_point3(p)).ok_or("the mesh is empty");
            let mut last = on_surface(&sculptor, stroke.points[0])?;
            if brush == Brush::Grab {
                sculptor.grab(&settings, last.0);
                sculptor.drag(&settings, to_local.transform_vector3(stroke.offset));
                continue;
            }
            sculptor.touch(&settings, last.0, last.1);
            for &point in &stroke.points[1..] {
                let next = on_surface(&sculptor, point)?;
                last = sculptor.stroke(&settings, last, next);
            }
        }
        self.get_mut(id)?.shape = Some(Shape::Mesh(sculptor.mesh().clone().into()));
        Ok(())
    }
}
