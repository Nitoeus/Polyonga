//! Bends finished meshes into the pose of their skeleton.

use super::{BoneId, HandWeights, Rig};
use crate::document::Document;
use crate::eval::{Evaluated, Evaluator};
use crate::object::ObjectId;
use glam::{Affine3A, Mat4};
use polyonga_geometry::rig::{Segment, Weights, bend, bend_again};
use std::sync::Arc;

/// What the bones of a mesh depend on.
#[derive(PartialEq)]
struct Rest {
    bones: Vec<Segment>,
    place: Mat4,
    follows: Option<BoneId>,
    painted: Option<Arc<HandWeights>>,
}

struct Pose {
    rig: Arc<Rig>,
    /// The mesh before the bones moved it.
    mesh: Arc<Evaluated>,
    shown: Arc<Evaluated>,
}

/// A mesh with its bones and its last pose.
pub(crate) struct Bound {
    mesh: Arc<Evaluated>,
    rest: Rest,
    weights: Arc<Weights>,
    pose: Option<Pose>,
    /// The poses before, which are written over while a clip plays.
    older: Vec<Arc<Evaluated>>,
}

impl Evaluator {
    /// Mesh of an object as it is shown and exported: in the pose of its skeleton.
    pub fn posed(&mut self, doc: &Document, id: ObjectId) -> Arc<Evaluated> {
        match doc.rig_of(id) {
            Some((root, rig)) => self.posed_as(doc, id, root, rig),
            None => self.shown(doc, id, None),
        }
    }

    /// The same in the pose of another skeleton with the same bones.
    pub fn posed_as(&mut self, doc: &Document, id: ObjectId, root: ObjectId, rig: &Arc<Rig>) -> Arc<Evaluated> {
        let mesh = self.shown(doc, id, Some(rig));
        if mesh.mesh.positions.is_empty() || !rig.is_posed() {
            return mesh;
        }
        let Some(bound) = self.bind(doc, id, root, rig) else { return mesh };
        let is_known = |p: &&Pose| Arc::ptr_eq(&p.rig, rig) && Arc::ptr_eq(&p.mesh, &mesh);
        if let Some(pose) = bound.pose.as_ref().filter(is_known) {
            return pose.shown.clone();
        }
        let unit = doc.rig_space(root).unit;
        let place = Affine3A::from_mat4(bound.rest.place);
        let back = place.inverse();
        let movements: Vec<_> = rig.movements(unit).into_iter().map(|m| back * m * place).collect();
        let (normals, weights) = (mesh.normals.as_ref(), &bound.weights);
        bound.older.extend(bound.pose.take().map(|p| p.shown));
        let free = bound.older.iter_mut().position(|o| o.reuse().is_some());
        let result = match free.map(|i| bound.older.swap_remove(i)) {
            Some(mut result) => {
                if let Some(copy) = result.reuse() {
                    bend_again(&mesh.mesh, normals, weights, &movements, copy);
                }
                result
            }
            None => {
                let (bent, normals) = bend(&mesh.mesh, normals, weights, &movements);
                Arc::new(mesh.bent(bent, normals))
            }
        };
        bound.older.truncate(2);
        bound.pose = Some(Pose { rig: rig.clone(), mesh, shown: result.clone() });
        result
    }

    /// The bones of every point of an object, by their place in the skeleton.
    pub fn weights(&mut self, doc: &Document, id: ObjectId) -> Option<Arc<Weights>> {
        let (root, rig) = doc.rig_of(id)?;
        Some(self.bind(doc, id, root, rig)?.weights.clone())
    }

    fn bind(&mut self, doc: &Document, id: ObjectId, root: ObjectId, rig: &Rig) -> Option<&mut Bound> {
        let mesh = self.object(doc, id);
        let space = doc.rig_space(root);
        let object = doc.get(id)?;
        let follows = object.follows.filter(|&b| rig.get(b).is_some());
        let place = space.to_world.inverse() * doc.world_matrix(id);
        let rest = Rest { bones: rig.segments(space.unit), place, follows, painted: object.weights.clone() };
        let is_known = self.bound.get(&id).is_some_and(|b| Arc::ptr_eq(&b.mesh, &mesh) && b.rest == rest);
        if !is_known {
            let weights = match (follows.and_then(|b| rig.index(b)), &rest.painted) {
                (Some(bone), _) => Weights::rigid(mesh.mesh.positions.len(), bone),
                (None, Some(painted)) => painted.on(&mesh.mesh, rig),
                (None, None) => {
                    let mut shown = mesh.mesh.clone();
                    shown.transform(place);
                    Weights::auto(&shown, &rest.bones)
                }
            };
            self.bound.insert(id, Bound { mesh, rest, weights: Arc::new(weights), pose: None, older: Vec::new() });
        }
        self.bound.get_mut(&id)
    }
}
