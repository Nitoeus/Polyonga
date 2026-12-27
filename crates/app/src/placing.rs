//! Placing a new part or shape with the mouse: it follows the pointer and rests on
//! whatever surface is below it.

use crate::i18n::I18n;
use glam::{Mat4, Quat, Vec3};
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::library::Part;
use polyonga_core::{
    Document, Evaluator, Instance, Lang, LocalText, ObjectId, ObjectSpec, Palette, Session, Transform,
};
use polyonga_render::pick::Hit;

pub struct Placing {
    pub part: Part,
    /// The part on its own, for the preview.
    ghost: Vec<Instance>,
    /// Palette of the project plus colors that the part would add.
    pub palette: Palette,
    /// Quarter turns around the vertical axis.
    turns: u32,
    pub position: Option<Vec3>,
}

/// Wraps a shape in a part so that both are placed the same way.
pub fn shape_part(shape: Shape, i18n: I18n, color: &str) -> Part {
    let name = i18n.sub("shape", shape.kind()).to_owned();
    let spec = ObjectSpec { name: name.clone(), shape: Some(shape), color: Some(color.into()), ..Default::default() };
    Part { id: "shape".into(), name: LocalText::same(name), objects: vec![spec] }
}

impl Placing {
    pub fn new(part: Part, palette: &Palette) -> Result<Self, String> {
        let mut doc = Document::default();
        doc.palette = palette.clone();
        doc.add_part(&part, Vec3::ZERO, Lang::En)?;
        let ghost = Evaluator::default().scene(&doc);
        Ok(Self { part, ghost, palette: doc.palette, turns: 0, position: None })
    }

    pub fn turn(&mut self) {
        self.turns = (self.turns + 1) % 4;
    }

    fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.turns as f32 * std::f32::consts::FRAC_PI_2)
    }

    fn bounds(&self) -> Bounds {
        let turn = Mat4::from_quat(self.rotation());
        let solid = self.ghost.iter().filter(|i| !i.is_operand);
        solid.fold(Bounds::EMPTY, |b, i| b.union(Instance { world: turn * i.world, ..i.clone() }.bounds()))
    }

    /// Finds the position for a surface point. The part touches the surface with its
    /// bounds; the other two axes snap to the grid.
    pub fn move_to(&mut self, hit: Option<Hit>, ground: Option<Vec3>, grid: Option<f32>) {
        let (point, normal) = match hit {
            Some(hit) => (hit.point, hit.normal),
            None => match ground {
                Some(point) => (point, Vec3::Y),
                None => return,
            },
        };
        let axis = normal.abs().max_position();
        let mut position = point;
        if let Some(step) = grid.filter(|s| *s > 0.0) {
            position = (point / step).round() * step;
        }
        let bounds = self.bounds();
        // Sloped surfaces only decide the height.
        let axis = if normal[axis].abs() > 0.9 { axis } else { 1 };
        position[axis] =
            if normal[axis] >= 0.0 { point[axis] - bounds.min[axis] } else { point[axis] - bounds.max[axis] };
        if axis != 1 {
            // Hanging on a wall: the part never sinks into the ground.
            position.y = position.y.max(-bounds.min.y);
        }
        // Avoids flickering between surfaces that share a plane.
        self.position = Some(position.map(|v| (v * 1000.0).round() / 1000.0));
    }

    pub fn instances(&self) -> Vec<Instance> {
        let Some(position) = self.position else { return Vec::new() };
        let place = Mat4::from_rotation_translation(self.rotation(), position);
        let solid = self.ghost.iter().filter(|i| !i.is_operand);
        solid.map(|i| Instance { world: place * i.world, ..i.clone() }).collect()
    }

    pub fn commit(&self, session: &mut Session, lang: Lang) -> Result<Option<ObjectId>, String> {
        let Some(position) = self.position else { return Ok(None) };
        let id = session.edit(|doc| {
            let id = doc.add_part(&self.part, Vec3::ZERO, lang)?;
            let start = doc.require(id)?.transform;
            let mut transform = Transform { position: position + self.rotation() * start.position, ..start };
            transform.set_quat(self.rotation() * start.quat());
            doc.set_transform(id, transform)?;
            Ok(id)
        })?;
        session.selection = vec![id];
        Ok(Some(id))
    }
}
