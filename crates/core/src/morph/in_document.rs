//! Shape keys as a part of the project.

use super::{ActiveMorph, MOST_KEYS, Morph, Morphs, Result, clean_value, shifted};
use crate::document::Document;
use crate::object::{Object, ObjectId};
use glam::Vec3;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

impl Document {
    fn morphs_mut(&mut self, id: ObjectId) -> Result<&mut Morphs> {
        let morphs = self.get_mut(id)?.morphs.as_mut().ok_or("this object has no shape keys")?;
        Ok(Arc::make_mut(morphs))
    }

    /// Adds a shape key that does nothing yet. The object becomes a mesh, and its modifiers
    /// stay. Returns the name without spaces around it.
    pub fn add_morph(&mut self, id: ObjectId, name: &str) -> Result<String> {
        self.begin_mesh_edit(id)?;
        let count = self.require(id)?.plain().map_or(0, |mesh| mesh.positions.len());
        self.insert_morph(id, name, vec![Vec3::ZERO; count])
    }

    /// Adds a shape key with the way of every point of the mesh.
    pub fn insert_morph(&mut self, id: ObjectId, name: &str, moves: Vec<Vec3>) -> Result<String> {
        let object = self.get_mut(id)?;
        object.leave_morph();
        let mesh = object.plain().filter(|_| !object.centered);
        let mesh = mesh.ok_or("the object has to be turned into a mesh first")?;
        if moves.len() != mesh.positions.len() || !moves.iter().all(|m| m.is_finite()) {
            return Err("a shape key needs one movement for every point".into());
        }
        let morphs = Arc::make_mut(object.morphs.get_or_insert_default());
        if morphs.keys.len() >= MOST_KEYS {
            return Err(format!("an object can have {MOST_KEYS} shape keys"));
        }
        let name = morphs.free_name(name)?;
        morphs.keys.push(Morph { name: name.clone(), value: 0.0, moves: Arc::new(moves) });
        Ok(name)
    }

    /// Lets every tool change one shape key from now on, or the mesh at rest again.
    pub fn edit_morph(&mut self, id: ObjectId, name: Option<&str>) -> Result {
        let object = self.get_mut(id)?;
        object.leave_morph();
        let Some(name) = name else { return Ok(()) };
        let rest = object.plain().cloned();
        let (Some(morphs), Some(rest)) = (&mut object.morphs, rest) else {
            return Err("this object has no shape keys".into());
        };
        let morphs = Arc::make_mut(morphs);
        let key = morphs.require(name)?;
        let shown = shifted(&rest, &morphs.keys[key].moves);
        morphs.active = Some(ActiveMorph { key, rest });
        object.shape = Some(polyonga_geometry::Shape::Mesh(shown));
        Ok(())
    }

    pub fn set_morph(&mut self, id: ObjectId, name: &str, value: f32) -> Result {
        if !value.is_finite() {
            return Err("the value of a shape key has to be a number".into());
        }
        let morphs = self.morphs_mut(id)?;
        let key = morphs.require(name)?;
        morphs.keys[key].value = clean_value(value);
        Ok(())
    }

    /// Renames a shape key, and what moves it in the clips of the skeleton above it.
    pub fn rename_morph(&mut self, id: ObjectId, name: &str, new: &str) -> Result {
        let before = self.clone();
        let morphs = self.morphs_mut(id)?;
        let key = morphs.require(name)?;
        if new.trim() == name {
            return Ok(());
        }
        let new = morphs.free_name(new)?;
        morphs.keys[key].name.clone_from(&new);
        // Linked copies get the new name, too.
        if !self.linked_with(id).is_empty() {
            self.sync_links(&before)?;
        }
        let has = |doc: &Self, id: ObjectId| doc.get(id).is_some_and(|o| o.morphs().iter().any(|k| k.name == name));
        let lost = |id: ObjectId| has(&before, id) && !has(self, id);
        let moves_it = |o: &&Arc<Object>| o.rig.as_ref().is_some_and(|rig| rig.find_shape(name).is_some());
        let rigged = self.objects.iter().filter(moves_it).map(|o| o.id);
        let rigged: Vec<ObjectId> = rigged.filter(|&root| self.subtree(root).into_iter().any(lost)).collect();
        for root in rigged {
            // Other parts can still have a key with the old name.
            let stays = self.morph_names(root).contains_key(name);
            self.edit_rig(root, |rig| rig.rename_shape(name, &new, stays))?;
        }
        Ok(())
    }

    pub fn delete_morph(&mut self, id: ObjectId, name: &str) -> Result {
        let object = self.get_mut(id)?;
        if object.active_morph().is_some() {
            object.leave_morph();
        }
        let morphs = self.morphs_mut(id)?;
        let key = morphs.require(name)?;
        morphs.keys.remove(key);
        if morphs.keys.is_empty() {
            self.get_mut(id)?.morphs = None;
        }
        Ok(())
    }

    /// Called after every edit. Clips forget shape keys that the last part of a model lost.
    pub(crate) fn sync_shapes(&mut self, before: &Document) -> Result {
        let gone_of = |o: &Arc<Object>| {
            let shapes = o.rig.as_ref().filter(|rig| !rig.shapes().is_empty())?.shapes();
            let (was, now) = (before.get(o.id).map(|o| before.morph_names(o.id))?, self.morph_names(o.id));
            let names = shapes.iter().map(|s| &s.name);
            let gone = names.filter(|name| was.contains_key(name.as_str()) && !now.contains_key(name.as_str()));
            Some((o.id, gone.cloned().collect::<Vec<String>>()))
        };
        let all: Vec<_> = self.objects.iter().filter_map(gone_of).filter(|(_, gone)| !gone.is_empty()).collect();
        all.into_iter().try_for_each(|(root, gone)| {
            self.edit_rig(root, |rig| {
                gone.iter().for_each(|name| rig.delete_shape(name));
                Ok(())
            })
        })
    }

    /// Names of the shape keys of an object and everything below it, in alphabetical order, each
    /// with the value of the first one.
    pub fn morph_names(&self, root: ObjectId) -> BTreeMap<&str, f32> {
        let mut out = BTreeMap::new();
        for object in self.subtree(root).into_iter().filter_map(|id| self.get(id)) {
            object.morphs().iter().for_each(|k| _ = out.entry(k.name.as_str()).or_insert(k.value));
        }
        out
    }

    /// The object whose shape key is edited.
    pub fn edited_morph(&self) -> Option<ObjectId> {
        let is_edited = |o: &&Arc<Object>| o.morphs.as_ref().is_some_and(|m| m.active().is_some());
        self.objects.iter().find(is_edited).map(|o| o.id)
    }

    /// The project without any shape key that is edited right now, which would otherwise go into
    /// files as the form of the object.
    pub fn at_rest(&self) -> Cow<'_, Self> {
        if self.edited_morph().is_none() {
            return Cow::Borrowed(self);
        }
        let mut doc = self.clone();
        doc.leave_morphs();
        Cow::Owned(doc)
    }

    /// Ends the editing of every shape key.
    pub fn leave_morphs(&mut self) {
        for object in &mut self.objects {
            if object.morphs.as_ref().is_some_and(|m| m.active().is_some()) {
                Arc::make_mut(object).leave_morph();
            }
        }
    }
}
