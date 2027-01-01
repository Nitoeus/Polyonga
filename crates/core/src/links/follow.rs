//! Makes linked objects equal to the one that was changed.

use super::Result;
use crate::document::{Document, MOST_OBJECTS};
use crate::object::{Object, ObjectId, ObjectModifier};
use crate::tree::Below;
use polyonga_geometry::{DIRECT_SWATCH, Shape};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Objects of a changed subtree and the ones that stand for them in another.
pub(super) type Twins = HashMap<ObjectId, ObjectId>;

/// What is found for the objects of one linked object in another one.
pub(super) struct Pairs {
    pub twins: Twins,
    /// Objects without a twin.
    missing: Vec<ObjectId>,
    /// Objects of the other one that are nobody's twin, by their parent and part.
    free: HashMap<(Option<ObjectId>, Option<u32>), ObjectId>,
}

/// What to copy from an object to its twin.
#[derive(Clone, Copy)]
pub(super) struct Shared {
    /// Shape and modifiers.
    pub form: bool,
    /// Parent, name and transform.
    pub place: bool,
}

pub(super) fn tree(root: ObjectId, below: &Below) -> Vec<ObjectId> {
    let mut out = vec![root];
    let mut i = 0;
    while i < out.len() {
        out.extend(below.get(&out[i]).into_iter().flatten());
        i += 1;
    }
    out
}

impl Document {
    /// Makes all `members` equal to `source`, except for what each one has for itself. Tells
    /// whether objects were added, removed, moved below another or linked with others.
    pub(super) fn pass_on(&mut self, source: ObjectId, members: &[ObjectId], below: &Below) -> Result<bool> {
        let from = tree(source, below);
        let count = self.objects.len();
        let mut unwanted = HashSet::new();
        let mut is_other = false;
        for &member in members.iter().filter(|&&m| m != source) {
            let (twins, left) = self.twins(&from, &tree(member, below))?;
            unwanted.extend(left);
            for &id in &from {
                let old = self.require(twins[&id])?.clone();
                self.copy_shared(id, &twins, Shared { form: true, place: id != source })?;
                let new = self.require(twins[&id])?;
                is_other |= (new.parent, new.link) != (old.parent, old.link);
            }
        }
        is_other |= self.objects.len() > count || !unwanted.is_empty();
        if !unwanted.is_empty() {
            self.objects.retain(|o| !unwanted.contains(&o.id));
        }
        Ok(is_other)
    }

    /// Finds what stands for each object of `from`. Parents come first in both lists.
    pub(super) fn pair(&self, from: &[ObjectId], to: &[ObjectId]) -> Result<Pairs> {
        let mut twins = Twins::from([(from[0], to[0])]);
        let mut free = HashMap::new();
        for &id in &to[1..] {
            let object = self.require(id)?;
            free.insert((object.parent, object.part), id);
        }
        let mut missing = Vec::new();
        for &id in &from[1..] {
            let object = self.require(id)?;
            let parent = object.parent.and_then(|p| twins.get(&p).copied());
            match parent.and_then(|parent| free.remove(&(Some(parent), object.part))) {
                Some(twin) => _ = twins.insert(id, twin),
                None => missing.push(id),
            }
        }
        Ok(Pairs { twins, missing, free })
    }

    /// Finds what stands for each object of `from`, adds what is missing, and returns the
    /// objects that stand for nothing.
    fn twins(&mut self, from: &[ObjectId], to: &[ObjectId]) -> Result<(Twins, HashSet<ObjectId>)> {
        let Pairs { mut twins, missing, free } = self.pair(from, to)?;
        // The oldest of a part comes last.
        let mut by_part: HashMap<Option<u32>, Vec<ObjectId>> = HashMap::new();
        free.iter().for_each(|(key, &twin)| by_part.entry(key.1).or_default().push(twin));
        by_part.values_mut().for_each(|twins| twins.sort_unstable_by(|a, b| b.cmp(a)));
        for id in missing {
            let object = self.require(id)?.clone();
            // It may only have moved to another place inside.
            let moved = by_part.get_mut(&object.part).and_then(Vec::pop);
            let twin = match moved {
                Some(twin) => twin,
                None => self.add_twin(&object, object.parent.and_then(|p| twins.get(&p).copied()))?,
            };
            twins.insert(id, twin);
        }
        Ok((twins, by_part.into_values().flatten().collect()))
    }

    pub(super) fn add_twin(&mut self, object: &Object, parent: Option<ObjectId>) -> Result<ObjectId> {
        if self.objects.len() >= MOST_OBJECTS {
            return Err("the project has too many objects".into());
        }
        self.add(Object { parent, rig: None, follows: None, weights: None, ..object.clone() })
    }

    pub(super) fn copy_shared(&mut self, id: ObjectId, twins: &Twins, shared: Shared) -> Result {
        let object = self.require(id)?.clone();
        let own = self.require(twins[&id])?;
        let mut next = Object::clone(own);
        if shared.form {
            let modifiers = object.modifiers.iter().filter_map(|m| match m {
                ObjectModifier::Boolean(b) => {
                    let mut b = *b;
                    b.operand = *twins.get(&b.operand)?;
                    Some(ObjectModifier::Boolean(b))
                }
                other => Some(other.clone()),
            });
            next.modifiers = modifiers.collect();
            next.shape = shape_for(&object, own);
            next.source.clone_from(&object.source);
            next.row.clone_from(&object.row);
            if let Some(row) = &mut next.row {
                Arc::make_mut(row).remap(twins);
            }
            next.morphs.clone_from(&object.morphs);
            (next.centered, next.smooth) = (object.centered, object.smooth);
            add_colors(&mut next.colors, own, &object);
        }
        if shared.place {
            next.parent = object.parent.and_then(|p| twins.get(&p).copied());
            next.name.clone_from(&object.name);
            (next.transform, next.visible) = (object.transform, object.visible);
            (next.link, next.part) = (object.link, object.part);
        }
        if !shares_shape(own, &next) || !own.same_settings(&next) {
            *self.get_mut(twins[&id])? = next;
        }
        Ok(())
    }
}

fn shares_shape(a: &Object, b: &Object) -> bool {
    match (&a.shape, &b.shape) {
        (Some(Shape::Mesh(a)), Some(Shape::Mesh(b))) => a.is_same(b),
        (a, b) => a == b,
    }
}

/// How many parts of a shape can have a color of their own.
fn slots(shape: &Option<Shape>) -> usize {
    match shape {
        Some(Shape::Mesh(mesh)) => {
            let slots = mesh.faces.iter().map(|f| f.slot).filter(|slot| slot & DIRECT_SWATCH == 0);
            slots.max().map_or(0, |slot| usize::from(slot) + 1)
        }
        Some(shape) => shape.slots().len(),
        None => 0,
    }
}

/// Parts of a shape that are new have the same color everywhere. The others keep theirs, also
/// when that is only the first color.
fn add_colors(colors: &mut Vec<u16>, own: &Object, object: &Object) {
    if object.colors.len() <= colors.len() || shares_shape(own, object) {
        return;
    }
    let known = slots(&own.shape).max(colors.len());
    if slots(&object.shape) > known && object.colors.len() > known {
        colors.resize(known, colors.first().copied().unwrap_or(0));
        colors.extend(&object.colors[known..]);
    }
}

/// The shape of a changed object for one that is linked with it. Colors of single faces stay
/// as long as there are the same faces.
fn shape_for(from: &Object, to: &Object) -> Option<Shape> {
    if let (Some(Shape::Mesh(new)), Some(Shape::Mesh(old))) = (&from.shape, &to.shape)
        && !new.is_same(old)
        && new.has_same_faces(old)
        && new.faces.iter().zip(&old.faces).any(|(a, b)| a.slot != b.slot)
    {
        let mut mesh = new.clone();
        mesh.faces.iter_mut().zip(&old.faces).for_each(|(face, old)| face.slot = old.slot);
        return Some(Shape::Mesh(mesh));
    }
    from.shape.clone()
}
