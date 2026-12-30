//! Lining objects up and giving them a real size.

use crate::document::Document;
use crate::eval::Evaluator;
use crate::object::ObjectId;
use glam::{Mat4, Vec3};
use polyonga_geometry::{Axis, Bounds, Place};

type Result<T = ()> = std::result::Result<T, String>;

impl Evaluator {
    /// World bounds of the topmost of the given objects, for [`Document::align`].
    pub fn boxes(&mut self, doc: &Document, ids: &[ObjectId]) -> Vec<(ObjectId, Bounds)> {
        let boxes = doc.top_level(ids).into_iter().map(|id| (id, self.bounds(doc, &[id])));
        boxes.filter(|(_, bounds)| !bounds.is_empty()).collect()
    }

    /// Size in meters along the axes of the object itself, with everything below it.
    pub fn size(&mut self, doc: &Document, id: ObjectId) -> Vec3 {
        let world = doc.world_matrix(id);
        let stretch = world.to_scale_rotation_translation().0.abs();
        let to_local = world.inverse();
        let wanted = doc.subtree(id);
        let parts = self.rest_scene(doc);
        let parts = parts.iter().filter(|i| wanted.contains(&i.id) && (!i.is_operand || i.id == id));
        let points = parts.flat_map(|i| {
            let local = to_local * i.world;
            i.mesh.mesh.positions.iter().map(move |&p| local.transform_point3(p))
        });
        let bounds = Bounds::from_points(points);
        if bounds.is_empty() { Vec3::ZERO } else { bounds.size() * stretch }
    }
}

impl Document {
    fn shift(&mut self, id: ObjectId, axis: Axis, distance: f32) -> Result {
        let step = Mat4::from_translation(axis.vec() * distance);
        self.set_world_matrix(id, step * self.world_matrix(id))
    }

    /// Lines objects up at the edge or the middle of the space they take up together.
    pub fn align(&mut self, boxes: &[(ObjectId, Bounds)], axis: Axis, place: Place) -> Result {
        if boxes.len() < 2 {
            return Err("select at least two objects first".into());
        }
        let i = axis as usize;
        let all = boxes.iter().fold(Bounds::EMPTY, |all, (_, b)| all.union(*b));
        let target = place.of(all.min[i], all.max[i]);
        boxes.iter().try_for_each(|(id, b)| self.shift(*id, axis, target - place.of(b.min[i], b.max[i])))
    }

    /// Makes the gaps between objects equal. The outer two stay where they are.
    pub fn distribute(&mut self, boxes: &[(ObjectId, Bounds)], axis: Axis) -> Result {
        if boxes.len() < 3 {
            return Err("select at least three objects first".into());
        }
        let i = axis as usize;
        let mut boxes = boxes.to_vec();
        boxes.sort_by(|a, b| a.1.center()[i].total_cmp(&b.1.center()[i]));
        let (first, last) = (boxes[0].1, boxes[boxes.len() - 1].1);
        let filled: f32 = boxes.iter().map(|(_, b)| b.size()[i]).sum();
        let gap = (last.max[i] - first.min[i] - filled) / (boxes.len() - 1) as f32;
        let mut at = first.min[i];
        for (id, b) in boxes {
            self.shift(id, axis, at - b.min[i])?;
            at += b.size()[i] + gap;
        }
        Ok(())
    }

    /// Lets every object stand on the ground on its own.
    pub fn drop_to_ground(&mut self, boxes: &[(ObjectId, Bounds)]) -> Result {
        boxes.iter().try_for_each(|(id, b)| self.shift(*id, Axis::Y, -b.min.y))
    }

    /// Mirrors objects across a plane through a point.
    pub fn flip(&mut self, ids: &[ObjectId], center: Vec3, axis: Axis) -> Result {
        let mirror = Mat4::from_translation(center)
            * Mat4::from_scale(Vec3::ONE - axis.vec() * 2.0)
            * Mat4::from_translation(-center);
        ids.iter().try_for_each(|&id| self.set_world_matrix(id, mirror * self.world_matrix(id)))
    }

    /// Scales an object from its current size to another one. Flat directions stay flat.
    pub fn set_size(&mut self, id: ObjectId, current: Vec3, wanted: Vec3) -> Result {
        if !wanted.is_finite() || wanted.min_element() < 0.0 {
            return Err("a size has to be a positive number".into());
        }
        let mut transform = self.require(id)?.transform;
        for i in 0..3 {
            if current[i] > 1e-6 {
                transform.scale[i] *= wanted[i].max(0.001) / current[i];
            }
        }
        self.set_transform(id, transform)
    }
}
