//! Mixes the shape keys of an object into its finished mesh.

use super::{Morphs, clean_value, shifted};
use crate::document::Document;
use crate::eval::{Evaluated, Evaluator, evaluate};
use crate::object::{Object, ObjectId};
use crate::rig::Rig;
use glam::{Mat4, Vec3};
use polyonga_geometry::follow::follow;
use polyonga_geometry::{Mesh, Normals, Shading, Shape, SharedMesh};
use std::sync::{Arc, OnceLock};

/// How the shape keys of an object change its finished mesh.
pub struct Shaping {
    object: Arc<Object>,
    operands: Vec<(Arc<Evaluated>, Mat4)>,
    /// The finished mesh at rest.
    pub rest: Arc<Evaluated>,
    /// Ways of the finished points, for keys that were needed.
    moves: Vec<OnceLock<Vec<Vec3>>>,
    shading: OnceLock<Option<Shading>>,
}

/// An object with its last values.
pub(crate) struct Shaped {
    shaping: Arc<Shaping>,
    values: Vec<f32>,
    shown: Arc<Evaluated>,
    /// The results before, which are written over while a clip plays.
    older: Vec<Arc<Evaluated>>,
}

impl Shaping {
    fn morphs(&self) -> Option<&Arc<Morphs>> {
        self.object.morphs.as_ref()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.object.morphs().iter().map(|k| k.name.as_str())
    }

    /// Whether the keys of another object do the same, whatever their values are.
    fn fits(&self, object: &Object, rest: &Arc<Evaluated>) -> bool {
        let same = |(a, b): (&super::Morph, &super::Morph)| a.name == b.name && a.same_moves(b);
        Arc::ptr_eq(&self.rest, rest)
            && self.object.morphs().len() == object.morphs().len()
            && self.object.morphs().iter().zip(object.morphs()).all(same)
    }

    /// Ways of the finished points for a whole key.
    pub fn moves(&self, key: usize) -> &[Vec3] {
        self.moves[key].get_or_init(|| {
            let (Some(morphs), Some(base)) = (self.morphs(), self.object.plain()) else { return Vec::new() };
            let moves = &morphs.keys()[key].moves;
            if self.object.modifiers.is_empty() {
                return moves.to_vec();
            }
            let moved = Object {
                shape: Some(Shape::Mesh(shifted(base, moves))),
                smooth: 0.0,
                unwrap: None,
                ..Object::clone(&self.object)
            };
            let moved = evaluate(&moved, &self.operands, None).mesh;
            let rest = &self.rest.mesh;
            if moved.has_same_faces(rest) {
                moved.positions.iter().zip(&rest.positions).map(|(a, b)| *a - *b).collect()
            } else {
                self.step_by_step(base, moves)
            }
        })
    }

    /// Takes the movements through one modifier after the other. A cut can run through other
    /// faces of the moved mesh, but those before and after it mostly have the same ones.
    fn step_by_step(&self, base: &Mesh, moves: &[Vec3]) -> Vec<Vec3> {
        let (mut rest, mut moves) = (base.clone(), moves.to_vec());
        let mut operands = self.operands.chunks(1);
        for modifier in &self.object.modifiers {
            let used = modifier.operand().and_then(|_| operands.next()).unwrap_or_default();
            let step = |mesh: SharedMesh| {
                let shape = Some(Shape::Mesh(mesh));
                let modifiers = vec![modifier.clone()];
                evaluate(
                    &Object { shape, modifiers, smooth: 0.0, unwrap: None, ..Object::clone(&self.object) },
                    used,
                    None,
                )
                .mesh
            };
            let (next, moved) = (step(rest.clone().into()), step(shifted(&rest, &moves)));
            moves = if moved.has_same_faces(&next) {
                moved.positions.iter().zip(&next.positions).map(|(a, b)| *a - *b).collect()
            } else {
                follow(&rest, &[&moves], &next).remove(0)
            };
            rest = next;
        }
        moves.resize(self.rest.mesh.positions.len(), Vec3::ZERO);
        moves
    }

    /// The finished mesh in the whole form of one key.
    pub fn whole(&self, key: usize) -> Arc<Evaluated> {
        let values: Vec<f32> = (0..self.moves.len()).map(|i| if i == key { 1.0 } else { 0.0 }).collect();
        self.shape(&values)
    }

    /// The finished mesh with these values, or the rest when all are zero.
    pub fn shape(&self, values: &[f32]) -> Arc<Evaluated> {
        if values.iter().all(|v| *v == 0.0) {
            return self.rest.clone();
        }
        let mut mesh = self.rest.mesh.clone();
        let normals = self.mix(values, &mut mesh);
        Arc::new(self.rest.bent(mesh, normals))
    }

    /// Puts the points of a copy of the rest where these values want them.
    fn mix(&self, values: &[f32], mesh: &mut Mesh) -> Option<Normals> {
        mesh.positions.clone_from(&self.rest.mesh.positions);
        for (key, &value) in values.iter().enumerate().filter(|(_, v)| **v != 0.0) {
            mesh.positions.iter_mut().zip(self.moves(key)).for_each(|(p, m)| *p += *m * value);
        }
        let angle = self.object.smooth;
        let shading = self.shading.get_or_init(|| (angle > 0.0).then(|| Shading::new(&self.rest.mesh, angle)));
        shading.as_ref().map(|s| s.normals(mesh))
    }
}

impl Shaped {
    /// Shows other values, in the memory of an older result if nobody needs that any more.
    fn show(&mut self, values: Vec<f32>) {
        let (shaping, rest) = (&self.shaping, &self.shaping.rest);
        let last = std::mem::replace(&mut self.shown, rest.clone());
        self.older.extend(Some(last).filter(|last| !Arc::ptr_eq(last, rest)));
        if values.iter().any(|v| *v != 0.0) {
            let free = self.older.iter_mut().position(|o| o.reuse().is_some());
            self.shown = match free.map(|i| self.older.swap_remove(i)) {
                Some(mut result) => {
                    if let Some((mesh, normals)) = result.reuse()
                        && let (Some(normals), Some(new)) = (normals, shaping.mix(&values, mesh))
                    {
                        *normals = new;
                    }
                    result
                }
                None => shaping.shape(&values),
            };
        }
        self.older.truncate(2);
        self.values = values;
    }
}

/// Values of the shape keys of an object, those of a skeleton first.
pub fn morph_values(object: &Object, rig: Option<&Rig>) -> Vec<f32> {
    let value = |k: &super::Morph| rig.and_then(|r| r.shape_value(&k.name)).unwrap_or(k.value);
    object.morphs().iter().map(|k| clean_value(value(k))).collect()
}

impl Evaluator {
    /// The shape keys of an object; `None` for one without, or while one of them is edited.
    pub fn shaping(&mut self, doc: &Document, id: ObjectId) -> Option<Arc<Shaping>> {
        let object = doc.get(id)?;
        let morphs = object.morphs.as_ref().filter(|m| m.active().is_none())?;
        let rest = self.object(doc, id);
        if let Some(known) = self.shaped.get(&id).filter(|s| s.shaping.fits(object, &rest)) {
            return Some(known.shaping.clone());
        }
        let shaping = Arc::new(Shaping {
            object: object.clone(),
            operands: self.operands_of(id),
            rest: rest.clone(),
            moves: morphs.keys().iter().map(|_| OnceLock::new()).collect(),
            shading: OnceLock::new(),
        });
        let shaped = Shaped { shaping: shaping.clone(), values: Vec::new(), shown: rest, older: Vec::new() };
        self.shaped.insert(id, shaped);
        Some(shaping)
    }

    /// Mesh of an object with its shape keys, but without the pose of its skeleton, which can
    /// have other values for them.
    pub fn shown(&mut self, doc: &Document, id: ObjectId, rig: Option<&Rig>) -> Arc<Evaluated> {
        let (Some(object), Some(shaping)) = (doc.get(id), self.shaping(doc, id)) else { return self.object(doc, id) };
        let values = morph_values(object, rig);
        let Some(known) = self.shaped.get_mut(&id) else { return shaping.shape(&values) };
        if known.values != values {
            known.show(values);
        }
        known.shown.clone()
    }

    /// Mesh of an object at rest that also knows what its shape keys do to it, so that it can
    /// become a plain mesh without losing them.
    pub fn finished(&mut self, doc: &Document, id: ObjectId) -> Arc<Evaluated> {
        let Some(shaping) = self.shaping(doc, id) else { return self.object(doc, id) };
        let rest = &shaping.rest;
        let mut out = rest.bent(rest.mesh.clone(), rest.normals.clone());
        out.moves = (0..shaping.moves.len()).map(|key| shaping.moves(key).to_vec()).collect();
        Arc::new(out)
    }
}
