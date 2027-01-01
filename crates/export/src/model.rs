//! The shapes of a model as they go into a file.

use crate::Selection;
use glam::{Mat4, Vec3};
use polyonga_core::geometry::Bounds;
use polyonga_core::geometry::rig::Weights;
use polyonga_core::morph::clean_value;
use polyonga_core::{Cover, Document, Evaluated, Evaluator, Instance, Morph, ObjectId, Shaping};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What ties a shape to a skeleton.
#[derive(Clone)]
pub struct Hold {
    /// Object that holds the skeleton.
    pub root: ObjectId,
    pub weights: Arc<Weights>,
}

/// A shape key of a part.
#[derive(Clone)]
pub struct Key {
    pub name: String,
    pub value: f32,
    /// Way of every point of the mesh.
    pub moves: Vec<Vec3>,
    /// The mesh in the whole form of the key, which tells how it is shaded then.
    pub whole: Arc<Evaluated>,
}

#[derive(Clone)]
pub struct Part {
    pub name: String,
    /// At rest when there are shape keys.
    pub mesh: Arc<Evaluated>,
    /// Shape keys, for files that can hold them.
    pub keys: Vec<Key>,
    /// Place in the project.
    pub world: Mat4,
    pub cover: Option<Cover>,
    pub hold: Option<Hold>,
}

impl Part {
    /// Points of the mesh as it is shown, with the values of its shape keys.
    pub(crate) fn points(&self) -> Vec<Vec3> {
        let mut out = self.mesh.mesh.positions.clone();
        for key in self.keys.iter().filter(|k| k.value != 0.0) {
            let value = clean_value(key.value);
            out.iter_mut().zip(&key.moves).for_each(|(p, way)| *p += *way * value);
        }
        out
    }
}

/// A shape and where it goes in its mesh.
pub(crate) struct Piece<'a> {
    pub part: &'a Part,
    pub place: Option<Mat4>,
}

#[derive(Clone, Default)]
pub struct Model {
    pub parts: BTreeMap<ObjectId, Part>,
}

impl Model {
    /// Shapes with a skeleton are at rest when it is written, and in their pose otherwise. Shape
    /// keys stay apart when `has_keys` is set, and are mixed into the mesh otherwise, as they
    /// also are in a pose that cannot be undone.
    pub(crate) fn new(
        doc: &Document,
        selection: &Selection,
        has_skeletons: bool,
        has_keys: bool,
    ) -> Result<Self, String> {
        let mut evaluator = Evaluator::default();
        let mut parts = BTreeMap::new();
        for object in doc.objects().iter().filter(|o| !o.is_group() && selection.contains(o.id)) {
            let id = object.id;
            let root = doc.rig_of(id).map(|(root, _)| root).filter(|&r| has_skeletons && selection.contains(r));
            let hold = root.and_then(|root| Some(Hold { root, weights: evaluator.weights(doc, id)? }));
            let is_posed = hold.is_none() && doc.rig_of(id).is_some_and(|(_, rig)| rig.is_posed());
            let shaping = evaluator.shaping(doc, id).filter(|_| has_keys && !is_posed);
            let mesh = match &shaping {
                Some(shaping) => shaping.rest.clone(),
                None if hold.is_some() => evaluator.shown(doc, id, None),
                None => evaluator.posed(doc, id),
            };
            let key = |(i, k): (usize, &Morph), shaping: &Shaping| Key {
                name: k.name.clone(),
                value: k.value,
                moves: shaping.moves(i).to_vec(),
                whole: shaping.whole(i),
            };
            let keys = shaping.iter().flat_map(|s| object.morphs().iter().enumerate().map(|k| key(k, s))).collect();
            if let Some(e) = &mesh.error {
                return Err(format!("'{}': {e}", object.name));
            }
            if mesh.mesh.faces.is_empty() {
                continue;
            }
            // A picture that nobody painted on yet would only make the file larger.
            let is_empty = |c: &Cover| object.painted.is_some() && c.picture.image.is_clear();
            let cover = evaluator.cover(doc, object).filter(|c| !is_empty(c));
            let part = Part { name: object.name.clone(), mesh, keys, world: doc.world_matrix(id), cover, hold };
            parts.insert(id, part);
        }
        Ok(Self { parts })
    }

    pub fn triangles(&self) -> usize {
        self.parts.values().map(|p| p.mesh.mesh.triangle_count()).sum()
    }

    /// The model in the project, ready to be drawn. Shape keys are at rest.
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

    /// Box around the model as it is shown, with the values of its shape keys.
    pub fn bounds(&self) -> Bounds {
        let one = |p: &Part| Bounds::from_points(p.points().into_iter().map(|v| p.world.transform_point3(v)));
        self.parts.values().fold(Bounds::EMPTY, |b, p| b.union(one(p)))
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
