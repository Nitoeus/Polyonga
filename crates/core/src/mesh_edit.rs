//! Objects whose points, edges and faces are edited directly.

use crate::document::Document;
use crate::eval::Evaluated;
use crate::object::{Object, ObjectId, ObjectModifier, Source};
use glam::Vec3;
use polyonga_geometry::{EditResult, MeshOp, Plane, Shape};
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

const IS_GROUP: &str = "a group has no mesh; pick one of its shapes";

impl Object {
    /// Shift from the edited mesh to the copy of it that the modifiers show first.
    pub fn mesh_offset(&self) -> Vec3 {
        let shift = |m: &ObjectModifier| match m {
            ObjectModifier::Geometry(m) => m.shift(),
            ObjectModifier::Boolean(_) => Vec3::ZERO,
        };
        self.modifiers.iter().map(shift).sum()
    }
}

impl Document {
    /// Makes the points of a shape editable. Modifiers stay, and so do the settings of the
    /// shape, for [`Document::back_to_shape`]. The faces keep the order of the shape.
    pub fn begin_mesh_edit(&mut self, id: ObjectId) -> Result {
        let object = self.require(id)?;
        let shape = object.shape.as_ref().ok_or(IS_GROUP)?;
        let is_mesh = matches!(shape, Shape::Mesh(_));
        if is_mesh && !object.centered {
            return Ok(());
        }
        let source = Source { shape: shape.clone(), centered: object.centered };
        let mut mesh = shape.build();
        if object.centered {
            mesh.translate(-mesh.bounds().center());
        }
        let object = self.get_mut(id)?;
        object.shape = Some(Shape::Mesh(mesh.into()));
        object.centered = false;
        if !is_mesh {
            object.source = Some(Box::new(source));
        }
        Ok(())
    }

    /// Brings back the shape that an edited mesh was made of. The edits are lost.
    pub fn back_to_shape(&mut self, id: ObjectId) -> Result {
        let object = self.get_mut(id)?;
        let source = object.source.take().ok_or("this object was not made from a shape")?;
        object.shape = Some(source.shape);
        object.morphs = None;
        object.centered = source.centered;
        Ok(())
    }

    /// Turns an object with everything its modifiers do into a plain mesh. Boolean operands
    /// are removed. Objects that already are plain meshes stay as they are.
    pub fn make_editable(&mut self, id: ObjectId, evaluated: &Evaluated) -> Result {
        let object = self.require(id)?;
        if object.is_group() {
            return Err(IS_GROUP.into());
        }
        if matches!(object.shape, Some(Shape::Mesh(_))) && object.modifiers.is_empty() && !object.centered {
            return Ok(());
        }
        if object.active_morph().is_some() {
            return Err("finish editing the shape key first".into());
        }
        let operands: Vec<_> = object.boolean_operands().collect();
        self.delete(&operands)?;
        // Linked copies have other colors for the same parts.
        let (mesh, colors) = match self.linked_root(id) {
            Some(_) => (evaluated.mesh.clone(), self.require(id)?.colors.clone()),
            None => evaluated.compact(),
        };
        let object = self.get_mut(id)?;
        object.shape = Some(Shape::Mesh(mesh.into()));
        object.colors = colors;
        object.modifiers.clear();
        object.centered = false;
        object.source = None;
        if let Some(morphs) = object.morphs.as_mut().filter(|m| m.keys().len() == evaluated.moves.len()) {
            Arc::make_mut(morphs).replace_moves(&evaluated.moves);
        }
        Ok(())
    }

    /// Edits a plain mesh and returns what to select next. The mesh of the result is empty.
    pub fn edit_mesh(&mut self, id: ObjectId, op: &MeshOp) -> Result<EditResult> {
        self.edit_mesh_symmetric(id, op, None)
    }

    /// Like [Self::edit_mesh], but does the same on the other side of a plane.
    pub fn edit_mesh_symmetric(&mut self, id: ObjectId, op: &MeshOp, plane: Option<Plane>) -> Result<EditResult> {
        let swatches = self.palette.swatches.len();
        if matches!(op, MeshOp::PaintFaces { swatch, .. } if *swatch as usize >= swatches) {
            return Err(format!("the palette has only {swatches} colors"));
        }
        let object = self.get_mut(id)?;
        if let Some(result) = object.mirror_half(op) {
            return result;
        }
        let Some(Shape::Mesh(mesh)) = &mut object.shape else {
            return Err("the object has to be turned into a mesh first".into());
        };
        let mut result = op.apply_symmetric(mesh, plane)?;
        *mesh = std::mem::take(&mut result.mesh).into();
        Ok(result)
    }
}
