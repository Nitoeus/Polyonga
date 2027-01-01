use crate::document::Document;
use crate::eval::Evaluated;
use crate::object::ObjectId;
use polyonga_geometry::Shape;
use polyonga_geometry::check::{check, repair};
use polyonga_geometry::follow::follow;
use std::sync::Arc;

impl Document {
    /// Fixes holes, flat triangles and turned faces of an object. Modifiers stay when the
    /// problem is in the mesh below them; otherwise the object becomes a plain mesh, and
    /// the result is true.
    pub fn repair(&mut self, id: ObjectId, evaluated: &Evaluated) -> Result<bool, String> {
        let is_base_broken = matches!(&self.require(id)?.shape, Some(Shape::Mesh(mesh)) if !check(mesh).is_clean());
        let was_mesh = matches!(self.require(id)?.shape, Some(Shape::Mesh(_)));
        if !is_base_broken {
            if check(&evaluated.mesh).is_clean() {
                return Ok(false);
            }
            self.make_editable(id, evaluated)?;
        }
        let object = self.get_mut(id)?;
        if let Some(Shape::Mesh(mesh)) = &mut object.shape {
            let old = std::mem::replace(mesh, repair(mesh).into());
            // The shape keys fit the mesh that was just made, which nobody else knows.
            if let Some(morphs) = object.morphs.as_mut().filter(|m| m.active().is_none()) {
                let lists: Vec<_> = morphs.keys().iter().map(|k| &k.moves[..]).collect();
                let moves = follow(&old, &lists, mesh);
                Arc::make_mut(morphs).replace_moves(&moves);
            }
        }
        Ok(!was_mesh)
    }
}
