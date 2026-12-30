//! The shapes of a model as they go into a file.

use crate::Selection;
use glam::Mat4;
use polyonga_core::geometry::Bounds;
use polyonga_core::geometry::rig::Weights;
use polyonga_core::{Cover, Document, Evaluated, Evaluator, Instance, ObjectId};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What ties a shape to a skeleton.
#[derive(Clone)]
pub struct Hold {
    /// Object that holds the skeleton.
    pub root: ObjectId,
    pub weights: Arc<Weights>,
}

#[derive(Clone)]
pub struct Part {
    pub name: String,
    pub mesh: Arc<Evaluated>,
    /// Place in the project.
    pub world: Mat4,
    pub cover: Option<Cover>,
    pub hold: Option<Hold>,
}

#[derive(Clone, Default)]
pub struct Model {
    pub parts: BTreeMap<ObjectId, Part>,
}

impl Model {
    /// Shapes with a skeleton are at rest when it is written, and in their pose otherwise.
    pub(crate) fn new(doc: &Document, selection: &Selection, has_skeletons: bool) -> Result<Self, String> {
        let mut evaluator = Evaluator::default();
        let mut parts = BTreeMap::new();
        for object in doc.objects().iter().filter(|o| !o.is_group() && selection.contains(o.id)) {
            let id = object.id;
            let root = doc.rig_of(id).map(|(root, _)| root).filter(|&r| has_skeletons && selection.contains(r));
            let hold = root.and_then(|root| Some(Hold { root, weights: evaluator.weights(doc, id)? }));
            let mesh = if hold.is_some() { evaluator.object(doc, id) } else { evaluator.posed(doc, id) };
            if let Some(e) = &mesh.error {
                return Err(format!("'{}': {e}", object.name));
            }
            if mesh.mesh.faces.is_empty() {
                continue;
            }
            // A picture that nobody painted on yet would only make the file larger.
            let is_empty = |c: &Cover| object.painted.is_some() && c.picture.image.is_clear();
            let cover = evaluator.cover(doc, object).filter(|c| !is_empty(c));
            let part = Part { name: object.name.clone(), mesh, world: doc.world_matrix(id), cover, hold };
            parts.insert(id, part);
        }
        Ok(Self { parts })
    }

    pub fn triangles(&self) -> usize {
        self.parts.values().map(|p| p.mesh.mesh.triangle_count()).sum()
    }

    /// The model in the project, ready to be drawn.
    pub fn instances(&self) -> Vec<Instance> {
        let one = |(&id, p): (&ObjectId, &Part)| Instance {
            id,
            world: p.world,
            mesh: p.mesh.clone(),
            cover: p.cover.clone(),
            is_operand: false,
        };
        self.parts.iter().map(one).collect()
    }

    pub fn bounds(&self) -> Bounds {
        self.instances().iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()))
    }

    /// Shapes that no skeleton moves.
    pub(crate) fn still(&self) -> impl Iterator<Item = (ObjectId, &Part)> {
        self.parts.iter().filter(|(_, p)| p.hold.is_none()).map(|(&id, p)| (id, p))
    }

    /// Shapes that the skeleton of an object moves.
    pub(crate) fn held_by(&self, root: ObjectId) -> Vec<&Part> {
        self.parts.values().filter(|p| p.hold.as_ref().is_some_and(|h| h.root == root)).collect()
    }
}
