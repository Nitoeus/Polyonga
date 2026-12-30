//! Copies objects inside of a project and between projects.

use crate::document::Document;
use crate::object::{Object, ObjectId, ObjectModifier};
use std::collections::{HashMap, HashSet};

impl Document {
    /// Copies objects with everything below them; returns the new top-level ids.
    pub fn duplicate(&mut self, ids: &[ObjectId]) -> Result<Vec<ObjectId>, String> {
        let mut roots = Vec::new();
        for id in self.top_level(ids) {
            let mut map = HashMap::new();
            for old in self.subtree(id) {
                let mut copy = (**self.require(old)?).clone();
                copy.parent = copy.parent.map(|p| map.get(&p).copied().unwrap_or(p));
                map.insert(old, self.add(copy)?);
            }
            self.remap_operands(&map)?;
            roots.push(map[&id]);
        }
        Ok(roots)
    }

    /// Lets copied booleans use the copies of their operands.
    fn remap_operands(&mut self, copies: &HashMap<ObjectId, ObjectId>) -> Result<(), String> {
        for &new in copies.values() {
            for modifier in &mut self.get_mut(new)?.modifiers {
                if let ObjectModifier::Boolean(b) = modifier {
                    b.operand = copies.get(&b.operand).copied().unwrap_or(b.operand);
                }
            }
        }
        Ok(())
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
        Ok(out.without_unused_images())
    }

    /// Adds every object of another project with its colors and pictures; returns the new top-level ids.
    pub fn merge(&mut self, other: &Document) -> Result<Vec<ObjectId>, String> {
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
        self.remap_operands(&copies)?;
        Ok(roots)
    }
}
