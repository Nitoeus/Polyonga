//! Copies objects inside of a project and between projects.

use crate::document::{Document, MOST_OBJECTS};
use crate::object::{Object, ObjectId};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

impl Document {
    /// Copies objects with everything below them; returns the new top-level ids. Linked copies
    /// among them stay linked with each other, but not with the originals.
    pub fn duplicate(&mut self, ids: &[ObjectId]) -> Result<Vec<ObjectId>, String> {
        let first = self.next_id;
        let ids = self.copy_objects(&self.top_level(ids))?;
        self.renew_links(first)?;
        // Only one of them can be edited.
        for copy in self.objects.iter_mut().filter(|o| o.id.0 >= first && o.active_morph().is_some()) {
            Arc::make_mut(copy).leave_morph();
        }
        Ok(ids)
    }

    /// Gives the links of all objects from this number on new numbers.
    fn renew_links(&mut self, first: u32) -> Result<(), String> {
        let linked = |o: &&Arc<Object>| o.id.0 >= first && o.link.is_some();
        let copies: Vec<ObjectId> = self.objects.iter().filter(linked).map(|o| o.id).collect();
        let mut numbers: HashMap<Option<u32>, u32> = HashMap::new();
        for id in copies {
            let old = self.require(id)?.link;
            let new = match numbers.get(&old) {
                Some(&new) => new,
                None => self.new_number()?,
            };
            numbers.insert(old, new);
            self.get_mut(id)?.link = Some(new);
        }
        let rows: Vec<ObjectId> =
            self.objects.iter().filter(|o| o.id.0 >= first && o.row.is_some()).map(|o| o.id).collect();
        for id in rows {
            if let Some(row) = &mut self.get_mut(id)?.row {
                Arc::make_mut(row).renumber(&numbers);
            }
        }
        Ok(())
    }

    /// Copies objects that are not below each other as they are. Only what is inside of a linked
    /// object stands for the same as before.
    pub(crate) fn copy_objects(&mut self, ids: &[ObjectId]) -> Result<Vec<ObjectId>, String> {
        let mut roots = Vec::new();
        for &id in ids {
            let mut map = HashMap::new();
            let mut inside = HashSet::new();
            let all = self.subtree(id);
            if self.objects.len() + all.len() > MOST_OBJECTS {
                return Err("the project has too many objects".into());
            }
            for old in all {
                let mut copy = (**self.require(old)?).clone();
                let is_inside = copy.parent.is_some_and(|p| inside.contains(&p));
                if !is_inside {
                    copy.part = None;
                }
                if is_inside || copy.link.is_some() {
                    inside.insert(old);
                }
                copy.parent = copy.parent.map(|p| map.get(&p).copied().unwrap_or(p));
                map.insert(old, self.add(copy)?);
            }
            self.remap(&map)?;
            roots.push(map[&id]);
        }
        Ok(roots)
    }

    /// Lets copied booleans and rows use the copies of their objects.
    pub(crate) fn remap(&mut self, copies: &HashMap<ObjectId, ObjectId>) -> Result<(), String> {
        copies.values().try_for_each(|&new| {
            self.get_mut(new)?.remap(copies);
            Ok(())
        })
    }

    /// A project with only these objects and everything below them. They keep their place
    /// in the world.
    pub fn extract(&self, ids: &[ObjectId]) -> Result<Document, String> {
        let mut out = self.clone();
        let roots = self.top_level(ids);
        for &id in &roots {
            out.reparent(id, None)?;
        }
        let wanted: HashSet<ObjectId> = roots.iter().flat_map(|&id| out.subtree(id)).collect();
        out.objects.retain(|o| wanted.contains(&o.id));
        out.references.clear();
        out.leave_morphs();
        out.tidy_links()?;
        Ok(out.without_unused_images())
    }

    /// Adds every object of another project with its colors and pictures; returns the new top-level ids.
    pub fn merge(&mut self, other: &Document) -> Result<Vec<ObjectId>, String> {
        let other = &*other.at_rest();
        let first = self.next_id;
        let mut roots = Vec::new();
        let mut copies: HashMap<ObjectId, ObjectId> = HashMap::new();
        let mut colors: HashMap<u16, u16> = HashMap::new();
        for root in other.children(None) {
            for old in other.subtree(root.id) {
                let mut copy = Object::clone(other.require(old)?);
                copy.parent = copy.parent.and_then(|p| copies.get(&p).copied());
                copy.map_swatches(|swatch| {
                    if let Some(&known) = colors.get(&swatch) {
                        return Ok(known);
                    }
                    let new = self.palette.adopt(other.palette.get(swatch))?;
                    colors.insert(swatch, new);
                    Ok(new)
                })?;
                self.adopt_texture(&mut copy, other);
                copies.insert(old, self.add(copy)?);
            }
            roots.push(copies[&root.id]);
        }
        self.remap(&copies)?;
        self.renew_links(first)?;
        Ok(roots)
    }
}
