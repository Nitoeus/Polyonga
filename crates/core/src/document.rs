use crate::object::{BooleanRef, Object, ObjectId, ObjectModifier, Transform};
use crate::palette::Palette;
use crate::reference::Reference;
use crate::texture::Picture;
use glam::Mat4;
use polyonga_geometry::{BooleanOp, Shape};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

/// Copies are not made beyond this, because copies inside of copies grow very quickly.
/// Files with more are refused.
pub(crate) const MOST_OBJECTS: usize = 100_000;

/// A whole project. Objects are shared, so cloning a document for undo is cheap.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    #[serde(default)]
    pub palette: Palette,
    pub(crate) objects: Vec<Arc<Object>>,
    pub(crate) next_id: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) images: Vec<Arc<Picture>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) references: Vec<Reference>,
}

impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        // Shared objects are equal without a look at their meshes.
        let same = |(a, b): (&Arc<Object>, &Arc<Object>)| Arc::ptr_eq(a, b) || a == b;
        let same_image = |(a, b): (&Arc<Picture>, &Arc<Picture>)| Arc::ptr_eq(a, b) || a == b;
        self.next_id == other.next_id
            && self.name == other.name
            && self.palette == other.palette
            && self.references == other.references
            && self.objects.len() == other.objects.len()
            && self.objects.iter().zip(&other.objects).all(same)
            && self.images.len() == other.images.len()
            && self.images.iter().zip(&other.images).all(same_image)
    }
}

impl Default for Document {
    fn default() -> Self {
        Self {
            name: "untitled".into(),
            palette: Palette::default(),
            objects: Vec::new(),
            next_id: 1,
            images: Vec::new(),
            references: Vec::new(),
        }
    }
}

impl Document {
    pub fn objects(&self) -> &[Arc<Object>] {
        &self.objects
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    pub fn get(&self, id: ObjectId) -> Option<&Arc<Object>> {
        self.place(id).map(|i| &self.objects[i])
    }

    /// Place of an object in the list. New objects come last with a higher number, so the
    /// list is nearly always sorted; only files from elsewhere may have another order.
    fn place(&self, id: ObjectId) -> Option<usize> {
        let quick = self.objects.binary_search_by_key(&id, |o| o.id).ok();
        quick.or_else(|| self.objects.iter().position(|o| o.id == id))
    }

    pub fn require(&self, id: ObjectId) -> Result<&Arc<Object>> {
        self.get(id).ok_or_else(|| format!("object {} does not exist", id.0))
    }

    pub fn get_mut(&mut self, id: ObjectId) -> Result<&mut Object> {
        let place = self.place(id).ok_or_else(|| format!("object {} does not exist", id.0))?;
        Ok(Arc::make_mut(&mut self.objects[place]))
    }

    /// Objects used as the second part of a boolean, mapped to their target.
    pub fn operands(&self) -> HashMap<ObjectId, ObjectId> {
        self.objects.iter().flat_map(|o| o.boolean_operands().map(|c| (c, o.id))).collect()
    }

    pub fn add(&mut self, mut object: Object) -> Result<ObjectId> {
        if let Some(parent) = object.parent {
            self.require(parent)?;
        }
        if !object.transform.is_usable() {
            return Err("position, rotation and scale must be finite and scale must not be zero".into());
        }
        object.id = ObjectId(self.next_id);
        self.next_id = self.next_id.checked_add(1).ok_or("the project has too many objects")?;
        let id = object.id;
        self.objects.push(Arc::new(object));
        Ok(id)
    }

    pub fn delete(&mut self, ids: &[ObjectId]) -> Result {
        let mut gone = HashSet::new();
        for &id in ids {
            self.require(id)?;
            gone.extend(self.subtree(id));
        }
        self.objects.retain(|o| !gone.contains(&o.id));
        self.drop_modifiers(|operand| gone.contains(&operand));
        Ok(())
    }

    fn drop_modifiers(&mut self, unwanted: impl Fn(ObjectId) -> bool) {
        for object in &mut self.objects {
            if object.boolean_operands().any(&unwanted) {
                Arc::make_mut(object).modifiers.retain(|m| !m.operand().is_some_and(&unwanted));
            }
        }
    }

    pub fn set_transform(&mut self, id: ObjectId, transform: Transform) -> Result {
        if !transform.is_usable() {
            return Err("position, rotation and scale must be finite and scale must not be zero".into());
        }
        self.get_mut(id)?.transform = transform;
        Ok(())
    }

    pub fn set_world_matrix(&mut self, id: ObjectId, world: Mat4) -> Result {
        let parent = self.require(id)?.parent;
        self.set_transform(id, Transform::from_matrix(self.parent_matrix(parent).inverse() * world))
    }

    /// Moves an object below another parent without moving it in the world.
    pub fn reparent(&mut self, id: ObjectId, parent: Option<ObjectId>) -> Result {
        if self.require(id)?.parent == parent {
            return Ok(());
        }
        if let Some(parent) = parent {
            self.require(parent)?;
            if self.subtree(id).contains(&parent) {
                return Err("an object cannot be placed inside itself".into());
            }
        }
        let world = self.world_matrix(id);
        let rig = self.rig_of(id).map(|r| r.0);
        let linked = self.linked_root(id);
        // Leaving the target ends a boolean.
        self.drop_modifiers(|operand| operand == id);
        self.get_mut(id)?.parent = parent;
        let part = self.require(id)?.part;
        let is_taken = |o: &Arc<Object>| o.id != id && o.part == part;
        if part.is_some() && (self.linked_root(id) != linked || self.children(parent).any(is_taken)) {
            // It would be taken for something else there.
            self.get_mut(id)?.part = None;
        }
        self.leave_rig(id, rig)?;
        self.set_world_matrix(id, world)
    }

    pub fn group(&mut self, ids: &[ObjectId], name: &str, origin: glam::Vec3) -> Result<ObjectId> {
        let ids = self.top_level(ids);
        let first = *ids.first().ok_or("nothing to group")?;
        let parent = self.require(first)?.parent;
        let mut group = Object::new(name, None);
        group.parent = parent;
        let id = self.add(group)?;
        self.set_world_matrix(id, Mat4::from_translation(origin))?;
        for child in ids {
            self.reparent(child, Some(id))?;
        }
        Ok(id)
    }

    /// Removes a group and returns the objects it held.
    pub fn ungroup(&mut self, id: ObjectId) -> Result<Vec<ObjectId>> {
        let group = self.require(id)?.clone();
        if !group.is_group() {
            return Err(format!("object {} is not a group", id.0));
        }
        let children: Vec<_> = self.children(Some(id)).map(|o| o.id).collect();
        for &child in &children {
            self.reparent(child, group.parent)?;
        }
        self.delete(&[id])?;
        Ok(children)
    }

    /// Uses `operand` to cut, join or intersect `target`. The operand becomes a child of
    /// the target and stays editable.
    pub fn boolean(&mut self, target: ObjectId, operand: ObjectId, op: BooleanOp) -> Result {
        if target == operand {
            return Err("pick two different objects".into());
        }
        for id in [target, operand] {
            if self.require(id)?.is_group() {
                return Err("booleans work on shapes, not on groups".into());
            }
        }
        self.reparent(operand, Some(target))?;
        self.drop_modifiers(|id| id == operand);
        self.get_mut(target)?.modifiers.push(ObjectModifier::Boolean(BooleanRef::new(op, operand)));
        Ok(())
    }

    /// Makes the seam of a boolean soft, or sharp again with a `blend` of 0.
    pub fn soften(&mut self, target: ObjectId, operand: ObjectId, blend: f32, detail: f32) -> Result {
        if ![blend, detail].iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Err("blend and detail have to be positive numbers".into());
        }
        let modifiers = self.get_mut(target)?.modifiers.iter_mut();
        let found = modifiers.filter_map(|m| if let ObjectModifier::Boolean(b) = m { Some(b) } else { None });
        let boolean = found.into_iter().find(|b| b.operand == operand).ok_or("these shapes are not combined")?;
        (boolean.blend, boolean.detail) = (blend, detail);
        Ok(())
    }

    /// Checks references after loading a file.
    pub fn validate(&mut self) -> Result {
        if self.objects.len() > MOST_OBJECTS {
            return Err("the project has too many objects".into());
        }
        self.palette.validate()?;
        self.validate_textures()?;
        self.validate_references();
        self.validate_rigs()?;
        let colors = self.palette.swatches.len();
        let mut seen = HashSet::new();
        let mut next_id = self.next_id.max(1);
        for object in &mut self.objects {
            next_id = next_id.max(object.id.0.checked_add(1).ok_or("the project has too many objects")?);
            if object.used_swatches().any(|s| usize::from(s) >= colors) {
                let known = |s: u16| Ok(if usize::from(s) < colors { s } else { 0 });
                Arc::make_mut(object).map_swatches(known)?;
            }
            if object.source.as_ref().is_some_and(|s| matches!(s.shape, Shape::Mesh(_))) {
                Arc::make_mut(object).source = None;
            }
            if object.row.as_ref().is_some_and(|row| object.shape.is_some() || !row.is_sound()) {
                // The copies are all still there; only the line is lost.
                Arc::make_mut(object).row = None;
            }
            if !seen.insert(object.id) {
                return Err(format!("object id {} is used twice", object.id.0));
            }
            if !(0.0..=180.0).contains(&object.smooth) {
                return Err(format!("object '{}' has an invalid smooth angle", object.name));
            }
            if !object.transform.is_usable() {
                return Err(format!("object '{}' has an invalid transform", object.name));
            }
            let source = object.source.as_ref().map(|s| &s.shape);
            for shape in object.shape.iter().chain(source) {
                let result = match shape {
                    Shape::Mesh(mesh) => mesh.validate(),
                    Shape::Text(text) => text.letters.check(),
                    _ => Ok(()),
                };
                result.map_err(|e| format!("object '{}': {e}", object.name))?;
            }
        }
        for object in self.objects.iter_mut().filter(|o| o.morphs.is_some()) {
            Arc::make_mut(object).validate_morphs();
        }
        self.check_tree()?;
        let parents: HashMap<_, _> = self.objects.iter().map(|o| (o.id, o.parent)).collect();
        for object in &mut self.objects {
            let id = object.id;
            let is_valid = |c: ObjectId| parents.get(&c) == Some(&Some(id));
            if object.boolean_operands().any(|c| !is_valid(c)) {
                Arc::make_mut(object).modifiers.retain(|m| m.operand().is_none_or(is_valid));
            }
        }
        // Links have their own numbers.
        let numbers = self.objects.iter().flat_map(|o| [o.link, o.part]).flatten().max().unwrap_or(0);
        self.next_id = next_id.max(numbers.checked_add(1).ok_or("the project has too many objects")?);
        Ok(())
    }
}
