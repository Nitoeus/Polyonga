use crate::document::Document;
use crate::eval::Evaluated;
use crate::object::ObjectId;
use polyonga_geometry::Shape;
use polyonga_geometry::check::{check, repair};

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
        if let Some(Shape::Mesh(mesh)) = &mut self.get_mut(id)?.shape {
            *mesh = repair(mesh).into();
        }
        Ok(!was_mesh)
    }
}
