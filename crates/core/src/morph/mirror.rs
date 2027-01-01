//! Shape keys on the other side of a mesh.

use super::{ActiveMorph, Result, shifted};
use crate::document::Document;
use crate::object::{Object, ObjectId};
use glam::Vec3;
use polyonga_geometry::follow::follow;
use polyonga_geometry::{Axis, EditResult, Mesh, MeshOp, Plane, Shape, SharedMesh};
use std::collections::HashSet;
use std::sync::Arc;

fn turned(axis: Axis, way: Vec3) -> Vec3 {
    way - axis.vec() * (2.0 * way.dot(axis.vec()))
}

impl Document {
    /// Adds the same shape key for the other side of the object, such as for the other eye.
    pub fn mirror_morph(&mut self, id: ObjectId, name: &str, new: &str, axis: Axis) -> Result<String> {
        self.get_mut(id)?.leave_morph();
        let object = self.require(id)?;
        let (Some(morphs), Some(mesh)) = (&object.morphs, object.plain()) else {
            return Err("this object has no shape keys".into());
        };
        let moves = &morphs.keys[morphs.require(name)?].moves;
        let plane = Plane::best(mesh, axis);
        let twins = plane.twins(mesh);
        // Points in one place, such as closed lips, have the same twin.
        let mut used = HashSet::new();
        let other = if twins.iter().all(|twin| twin.is_some_and(|twin| used.insert(twin))) {
            twins.into_iter().flatten().map(|twin| turned(axis, moves[twin as usize])).collect()
        } else {
            let mut mirrored = Mesh::clone(mesh);
            for (p, twin) in mirrored.positions.iter_mut().zip(twins) {
                *p = twin.map_or_else(|| plane.mirror(*p), |twin| mesh.positions[twin as usize]);
            }
            let moves: Vec<Vec3> = moves.iter().map(|&m| turned(axis, m)).collect();
            follow(&mirrored, &[&moves], mesh).remove(0)
        };
        self.insert_morph(id, new, other)
    }
}

impl Object {
    /// Replaces one half of the mesh at rest by the mirrored other one, and the same half of
    /// every shape key. `None` for an object without keys or another operation.
    pub(crate) fn mirror_half(&mut self, op: &MeshOp) -> Option<Result<EditResult>> {
        let &MeshOp::MirrorHalf { axis, at, positive } = op else { return None };
        let morphs = self.morphs.clone()?;
        let rest = self.plain().and_then(|_| self.rest())?;
        let at = at.unwrap_or_else(|| Plane::best(&rest, axis).at);
        let mut result = match (MeshOp::MirrorHalf { axis, at: Some(at), positive }).apply(&rest) {
            Ok(result) => result,
            Err(error) => return Some(Err(error)),
        };
        let new = std::mem::take(&mut result.mesh);
        let lists: Vec<&[Vec3]> = morphs.keys.iter().map(|k| &k.moves[..]).collect();
        let mut moved = follow(&rest, &lists, &new);
        // The mirrored faces come after the others, in the same order but turned around.
        let (kept, mirrored) = new.faces.split_at(new.faces.len() / 2);
        let sides = kept.iter().zip(mirrored).flat_map(|(a, b)| a.verts.iter().zip(b.verts.iter().rev()));
        let sides: Vec<(usize, usize)> = sides.map(|(&a, &b)| (a as usize, b as usize)).collect();
        for moves in &mut moved {
            for &(v, twin) in &sides {
                let other = turned(axis, moves[v]);
                // Points on the mirror stay there.
                moves[twin] = if v == twin { (moves[v] + other) * 0.5 } else { other };
            }
        }
        let mut next = super::Morphs::clone(&morphs);
        next.replace_moves(&moved);
        let rest = SharedMesh::from(new);
        let mut shown = None;
        if let Some(ActiveMorph { key, .. }) = next.active.take() {
            shown = Some(shifted(&rest, &moved[key]));
            next.active = Some(ActiveMorph { key, rest: rest.clone() });
        }
        self.shape = Some(Shape::Mesh(shown.unwrap_or(rest)));
        self.morphs = Some(Arc::new(next));
        Some(Ok(result))
    }
}
