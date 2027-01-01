use crate::document::Document;
pub use crate::evaluated::Evaluated;
use crate::morph::Shaped;
use crate::object::{BooleanRef, Object, ObjectId, ObjectModifier};
use crate::painted::Carried;
use crate::rig::{Bound, Rig};
use crate::texture::Cover;
use glam::{Mat4, UVec2, Vec3};
use polyonga_geometry::csg::boolean;
use polyonga_geometry::remesh::blend;
use polyonga_geometry::{Bounds, Face, Mesh, Modifier, Normals, Uvs};
use std::collections::HashMap;
use std::sync::Arc;

/// Meshes above this size are cut off to keep the editor responsive.
pub(crate) const MAX_FACES: usize = 200_000;

/// An evaluated object placed in the world.
#[derive(Clone)]
pub struct Instance {
    pub id: ObjectId,
    pub world: Mat4,
    pub mesh: Arc<Evaluated>,
    /// Picture on the surface.
    pub cover: Option<Cover>,
    /// Set for boolean operands: they shape their target but are not part of the model.
    pub is_operand: bool,
}

impl Instance {
    pub fn bounds(&self) -> Bounds {
        self.mesh.bounds_in(self.world)
    }
}

struct CacheEntry {
    object: Arc<Object>,
    operands: Vec<(Arc<Evaluated>, Mat4)>,
    layout: Option<Layout>,
    result: Arc<Evaluated>,
}

/// What laying an object flat depends on besides the object.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    unit: Vec3,
    page: [u32; 2],
}

impl Layout {
    fn of(doc: &Document, object: &Object) -> Option<Self> {
        object.unwrap?;
        let unit = doc.unit_lengths(object.id);
        // Only the proportions matter, so that growing as a whole changes nothing.
        let unit = (unit / unit.max_element() * 1e4).round().max(Vec3::ONE) / 1e4;
        Some(Self { unit, page: doc.page(object) })
    }
}

/// How a model with a skeleton is shown. Its shape keys have the values of the project, unless
/// those of the skeleton replace them.
#[derive(Clone, Debug, PartialEq)]
pub enum Stance {
    /// Without any pose.
    Rest,
    /// In the pose that belongs to the project.
    Own,
    /// In that of a skeleton with the same bones, such as a moment of a clip.
    As(Arc<Rig>),
}

/// Turns objects into meshes and remembers the results until an input changes.
#[derive(Default)]
pub struct Evaluator {
    cache: HashMap<ObjectId, CacheEntry>,
    /// The last object that was built for every number of linked copies, which often have
    /// the same mesh.
    twins: HashMap<u32, ObjectId>,
    pub(crate) carried: HashMap<ObjectId, Carried>,
    pub(crate) bound: HashMap<ObjectId, Bound>,
    pub(crate) shaped: HashMap<ObjectId, Shaped>,
}

impl Evaluator {
    /// Mesh of an object at rest, without its shape keys and the pose of its skeleton.
    pub fn object(&mut self, doc: &Document, id: ObjectId) -> Arc<Evaluated> {
        let Some(object) = doc.get(id) else { return Arc::default() };
        // Operands are always children, so this recursion follows the tree and ends.
        let operands: Vec<(Arc<Evaluated>, Mat4)> = object
            .boolean_operands()
            .map(|c| (self.shown(doc, c, None), doc.get(c).map_or(Mat4::IDENTITY, |o| o.transform.matrix())))
            .collect();
        let layout = Layout::of(doc, object);
        let is_equal = |entry: &&CacheEntry| {
            let same_object = Arc::ptr_eq(&entry.object, object) || entry.object.same_geometry(object);
            let same_operands = entry.operands.len() == operands.len()
                && entry.operands.iter().zip(&operands).all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1);
            same_object && same_operands && entry.layout == layout
        };
        if let Some(entry) = self.cache.get(&id).filter(is_equal) {
            return entry.result.clone();
        }
        let number = object.link.or(object.part);
        let twin = number.and_then(|n| self.twins.insert(n, id)).and_then(|twin| self.cache.get(&twin));
        let result = match twin.filter(is_equal) {
            Some(twin) => twin.result.clone(),
            None => Arc::new(evaluate(object, &operands, layout)),
        };
        self.cache.insert(id, CacheEntry { object: object.clone(), operands, layout, result: result.clone() });
        result
    }

    /// The finished shapes that the last mesh of an object was cut with.
    pub(crate) fn operands_of(&self, id: ObjectId) -> Vec<(Arc<Evaluated>, Mat4)> {
        self.cache.get(&id).map_or(Vec::new(), |entry| entry.operands.clone())
    }

    /// Remembers a mesh that was already computed for a plain mesh object that is not laid flat.
    pub fn adopt(&mut self, doc: &Document, id: ObjectId, result: Arc<Evaluated>) {
        if let Some(object) = doc.get(id).filter(|o| o.modifiers.is_empty() && o.unwrap.is_none()) {
            self.cache.insert(id, CacheEntry { object: object.clone(), operands: Vec::new(), layout: None, result });
        }
    }

    /// Every visible shape of the document in its pose.
    pub fn scene(&mut self, doc: &Document) -> Vec<Instance> {
        self.scene_with(doc, |_| Stance::Own)
    }

    /// The same without any pose and without shape keys.
    pub fn rest_scene(&mut self, doc: &Document) -> Vec<Instance> {
        self.scene_of(doc, |_| Stance::Rest, |_| true)
    }

    /// `stance` tells how models are shown, by the object that holds the skeleton.
    pub fn scene_with(&mut self, doc: &Document, stance: impl Fn(ObjectId) -> Stance) -> Vec<Instance> {
        self.scene_of(doc, stance, |_| false)
    }

    /// The same with some objects as they are below their shape keys and their bones. Also
    /// forgets objects that no longer exist.
    pub fn scene_of(
        &mut self,
        doc: &Document,
        stance: impl Fn(ObjectId) -> Stance,
        is_bare: impl Fn(ObjectId) -> bool,
    ) -> Vec<Instance> {
        self.cache.retain(|&id, _| doc.get(id).is_some());
        self.shaped.retain(|&id, _| doc.get(id).is_some_and(|o| o.morphs.is_some()));
        self.carried.retain(|&id, _| doc.get(id).is_some());
        self.bound.retain(|&id, _| doc.get(id).is_some());
        self.twins.retain(|_, id| doc.get(*id).is_some());
        let operands = doc.operands();
        doc.objects()
            .iter()
            .filter(|o| !o.is_group() && doc.is_shown(o.id))
            .map(|o| {
                let is_operand = operands.contains_key(&o.id);
                let root = doc.rig_of(o.id).filter(|_| !is_operand).map(|(root, _)| root);
                let mesh = match root.map(|root| (root, stance(root))) {
                    _ if is_bare(o.id) => self.object(doc, o.id),
                    None | Some((_, Stance::Rest)) => self.shown(doc, o.id, None),
                    Some((_, Stance::Own)) => self.posed(doc, o.id),
                    Some((root, Stance::As(rig))) => self.posed_as(doc, o.id, root, &rig),
                };
                Instance { id: o.id, world: doc.world_matrix(o.id), mesh, cover: self.cover(doc, o), is_operand }
            })
            .collect()
    }

    /// World bounds of objects including their children; empty when there is nothing to show.
    pub fn bounds(&mut self, doc: &Document, ids: &[ObjectId]) -> Bounds {
        let wanted = doc.subtrees(ids);
        let instances = self.scene(doc);
        instances
            .iter()
            .filter(|i| wanted.contains(&i.id) && (!i.is_operand || ids.contains(&i.id)))
            .fold(Bounds::EMPTY, |b, i| b.union(i.bounds()))
    }
}

pub(crate) fn evaluate(object: &Object, operands: &[(Arc<Evaluated>, Mat4)], layout: Option<Layout>) -> Evaluated {
    let Some(shape) = &object.shape else { return Evaluated::default() };
    let mut mesh = shape.build();
    let mut error = None;
    let mut reduced = None;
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
                if let Modifier::Decimate { .. } = modifier {
                    reduced = Some((mesh.triangle_count(), next.triangle_count()));
                }
                mesh = next;
            }
            ObjectModifier::Boolean(b) => {
                let Some((operand, matrix)) = operands.next() else { continue };
                let mut other = operand.baked();
                other.transform(*matrix);
                let (result, problem) = combine(&mesh, &other, b);
                mesh = result.unwrap_or(mesh);
                error = problem.or(error);
            }
        }
    }
    if mesh.positions.iter().any(|p: &Vec3| !p.is_finite()) {
        return Evaluated { error: Some("the shape produced invalid coordinates".into()), ..Evaluated::default() };
    }
    let swatches = mesh.faces.iter().map(|f: &Face| object.swatch(f.slot)).collect();
    let normals = (object.smooth > 0.0).then(|| Normals::smooth(&mesh, object.smooth));
    let mut uvs = None;
    let mut keeps_paint = false;
    if let Some((how, layout)) = object.unwrap.zip(layout) {
        let page = UVec2::from(layout.page).as_vec2();
        let painted = object.painted.as_ref().filter(|p| p.unwrap == how);
        uvs = painted.and_then(|p| p.uvs(&mesh, layout.unit, page));
        keeps_paint = uvs.is_some();
        uvs = uvs.or_else(|| Some(Uvs::unwrap(&mesh, layout.unit, how.angle, page, how.gap)));
    }
    Evaluated { mesh, swatches, normals, uvs, keeps_paint, error, reduced, ..Evaluated::default() }
}

/// Falls back to a sharp seam where a soft one is not possible.
fn combine(a: &Mesh, b: &Mesh, how: &BooleanRef) -> (Option<Mesh>, Option<String>) {
    let mut problem = None;
    if how.blend > 0.0 {
        match blend(a, b, how.op, how.blend, how.detail) {
            Ok(mesh) if mesh.faces.len() <= MAX_FACES => return (Some(mesh), None),
            Ok(_) => problem = Some("the detail is too fine for an object of this size".into()),
            Err(e) => problem = Some(e),
        }
    }
    match boolean(a, b, how.op) {
        Ok(mesh) => (Some(mesh), problem),
        Err(e) => (None, problem.or(Some(e))),
    }
}
