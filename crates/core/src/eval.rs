use crate::document::Document;
use crate::object::{Object, ObjectId, ObjectModifier};
use glam::{Mat4, Vec3};
use polyonga_geometry::csg::boolean;
use polyonga_geometry::{Bounds, DIRECT_SWATCH, Face, Mesh};
use std::collections::HashMap;
use std::sync::Arc;

/// Meshes above this size are cut off to keep the editor responsive.
const MAX_FACES: usize = 200_000;

/// Finished mesh of one object in its local space.
#[derive(Debug, Default)]
pub struct Evaluated {
    pub mesh: Mesh,
    /// Palette index of each face.
    pub swatches: Vec<u16>,
    /// Problem to show to the user; the mesh is then the best available result.
    pub error: Option<String>,
}

impl Evaluated {
    /// Mesh whose faces carry their colors directly, independent of the object.
    pub fn baked(&self) -> Mesh {
        let mut mesh = self.mesh.clone();
        for (face, swatch) in mesh.faces.iter_mut().zip(&self.swatches) {
            face.slot = DIRECT_SWATCH | swatch;
        }
        mesh
    }

    /// Mesh whose face slots index the returned list of palette colors.
    pub fn compact(&self) -> (Mesh, Vec<u16>) {
        let mut mesh = self.mesh.clone();
        let mut used: Vec<u16> = Vec::new();
        for (face, &swatch) in mesh.faces.iter_mut().zip(&self.swatches) {
            let slot = used.iter().position(|&s| s == swatch).unwrap_or_else(|| {
                used.push(swatch);
                used.len() - 1
            });
            face.slot = slot as u16;
        }
        (mesh, used)
    }
}

/// An evaluated object placed in the world.
#[derive(Clone)]
pub struct Instance {
    pub id: ObjectId,
    pub world: Mat4,
    pub mesh: Arc<Evaluated>,
    /// Set for boolean operands: they shape their target but are not part of the model.
    pub is_operand: bool,
}

impl Instance {
    pub fn bounds(&self) -> Bounds {
        Bounds::from_points(self.mesh.mesh.positions.iter().map(|&p| self.world.transform_point3(p)))
    }
}

struct CacheEntry {
    object: Arc<Object>,
    operands: Vec<(Arc<Evaluated>, Mat4)>,
    result: Arc<Evaluated>,
}

/// Turns objects into meshes and remembers the results until an input changes.
#[derive(Default)]
pub struct Evaluator {
    cache: HashMap<ObjectId, CacheEntry>,
}

impl Evaluator {
    pub fn object(&mut self, doc: &Document, id: ObjectId) -> Arc<Evaluated> {
        let Some(object) = doc.get(id) else { return Arc::default() };
        // Operands are always children, so this recursion follows the tree and ends.
        let operands: Vec<(Arc<Evaluated>, Mat4)> = object
            .boolean_operands()
            .map(|c| (self.object(doc, c), doc.get(c).map_or(Mat4::IDENTITY, |o| o.transform.matrix())))
            .collect();
        if let Some(entry) = self.cache.get(&id) {
            let same_object = Arc::ptr_eq(&entry.object, object) || entry.object.same_geometry(object);
            let same_operands = entry.operands.len() == operands.len()
                && entry.operands.iter().zip(&operands).all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1);
            if same_object && same_operands {
                return entry.result.clone();
            }
        }
        let result = Arc::new(evaluate(object, &operands));
        self.cache.insert(id, CacheEntry { object: object.clone(), operands, result: result.clone() });
        result
    }

    /// Every visible shape of the document. Also forgets objects that no longer exist.
    pub fn scene(&mut self, doc: &Document) -> Vec<Instance> {
        self.cache.retain(|&id, _| doc.get(id).is_some());
        let operands = doc.operands();
        doc.objects()
            .iter()
            .filter(|o| !o.is_group() && doc.is_shown(o.id))
            .map(|o| Instance {
                id: o.id,
                world: doc.world_matrix(o.id),
                mesh: self.object(doc, o.id),
                is_operand: operands.contains_key(&o.id),
            })
            .collect()
    }

    /// World bounds of objects including their children; empty when there is nothing to show.
    pub fn bounds(&mut self, doc: &Document, ids: &[ObjectId]) -> Bounds {
        let wanted: Vec<_> = ids.iter().flat_map(|&id| doc.subtree(id)).collect();
        let instances = self.scene(doc);
        instances
            .iter()
            .filter(|i| wanted.contains(&i.id) && (!i.is_operand || ids.contains(&i.id)))
            .fold(Bounds::EMPTY, |b, i| b.union(i.bounds()))
    }
}

fn evaluate(object: &Object, operands: &[(Arc<Evaluated>, Mat4)]) -> Evaluated {
    let Some(shape) = &object.shape else { return Evaluated::default() };
    let mut mesh = shape.build();
    let mut error = None;
    if object.centered {
        mesh.translate(-mesh.bounds().center());
    }
    let mut operands = operands.iter();
    for modifier in &object.modifiers {
        match modifier {
            ObjectModifier::Geometry(modifier) => {
                let too_many = || Some(format!("{} makes more than {MAX_FACES} faces", modifier.kind()));
                // Checked first, because building millions of faces could use up all memory.
                if modifier.faces_after(&mesh) > MAX_FACES {
                    error = too_many();
                    break;
                }
                let next = modifier.apply(mesh.clone());
                if next.faces.len() > MAX_FACES {
                    error = too_many();
                    break;
                }
                mesh = next;
            }
            ObjectModifier::Boolean(b) => {
                let Some((operand, matrix)) = operands.next() else { continue };
                let mut other = operand.baked();
                other.transform(*matrix);
                match boolean(&mesh, &other, b.op) {
                    Ok(result) => mesh = result,
                    Err(e) => error = Some(e),
                }
            }
        }
    }
    if mesh.positions.iter().any(|p: &Vec3| !p.is_finite()) {
        return Evaluated { error: Some("the shape produced invalid coordinates".into()), ..Evaluated::default() };
    }
    let swatches = mesh.faces.iter().map(|f: &Face| object.swatch(f.slot)).collect();
    Evaluated { mesh, swatches, error }
}
