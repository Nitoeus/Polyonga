//! Which object holds which, and what follows from that.

use crate::document::{Document, MOST_OBJECTS};
use crate::object::{Object, ObjectId};
use glam::Mat4;
use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Objects directly below others, in the order of the project.
pub(crate) type Below = HashMap<ObjectId, Vec<ObjectId>>;

/// Groups inside of groups. Everything asks for what is above an object.
const MOST_LEVELS: usize = 1000;

impl Document {
    /// Refuses edits after which the project could be saved but not opened again.
    pub(crate) fn check_change(&self, before: &Document) -> Result<(), String> {
        if self.objects.len() > MOST_OBJECTS.max(before.objects.len()) {
            return Err("the project has too many objects".into());
        }
        let is_same = |(a, b): (&Arc<Object>, &Arc<Object>)| Arc::ptr_eq(a, b) || (a.id, a.parent) == (b.id, b.parent);
        let has_same_tree =
            self.objects.len() == before.objects.len() && self.objects.iter().zip(&before.objects).all(is_same);
        if has_same_tree { Ok(()) } else { self.check_tree() }
    }

    /// Refuses files whose objects do not hang together as a tree.
    pub(crate) fn check_tree(&self) -> Result<(), String> {
        let ids: HashSet<ObjectId> = self.objects.iter().map(|o| o.id).collect();
        if let Some(object) = self.objects.iter().find(|o| o.parent.is_some_and(|p| !ids.contains(&p))) {
            return Err(format!("object '{}' has a missing parent", object.name));
        }
        let below = self.below();
        let mut level: Vec<ObjectId> = self.children(None).map(|o| o.id).collect();
        let mut reached = HashSet::new();
        for _ in 0..MOST_LEVELS {
            reached.extend(level.iter().copied());
            level = level.iter().filter_map(|id| below.get(id)).flatten().copied().collect();
        }
        if !level.is_empty() {
            return Err("there are too many groups inside of each other".into());
        }
        // Nothing leads to objects that hold each other in a ring.
        match self.objects.iter().find(|o| !reached.contains(&o.id)) {
            Some(object) => Err(format!("object '{}' is its own parent", object.name)),
            None => Ok(()),
        }
    }

    pub(crate) fn below(&self) -> Below {
        let mut out = Below::new();
        for object in &self.objects {
            if let Some(parent) = object.parent {
                out.entry(parent).or_default().push(object.id);
            }
        }
        out
    }

    pub fn children(&self, parent: Option<ObjectId>) -> impl Iterator<Item = &Arc<Object>> {
        self.objects.iter().filter(move |o| o.parent == parent)
    }

    /// The object and everything below it, parents first.
    pub fn subtree(&self, id: ObjectId) -> Vec<ObjectId> {
        // Looking through all objects is quickest for a few, but not for each of thousands.
        const FEW: usize = 32;
        let below = LazyCell::new(|| self.below());
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            if i < FEW {
                out.extend(self.children(Some(out[i])).map(|o| o.id));
            } else {
                out.extend(below.get(&out[i]).into_iter().flatten());
            }
            i += 1;
        }
        out
    }

    /// The objects and everything below them.
    pub fn subtrees(&self, ids: &[ObjectId]) -> HashSet<ObjectId> {
        let children = self.below();
        let mut out = HashSet::new();
        let mut open = ids.to_vec();
        while let Some(id) = open.pop() {
            if out.insert(id) {
                open.extend(children.get(&id).into_iter().flatten());
            }
        }
        out
    }

    pub(crate) fn ancestors(&self, id: ObjectId) -> impl Iterator<Item = &Arc<Object>> {
        std::iter::successors(self.get(id), |o| o.parent.and_then(|p| self.get(p))).skip(1)
    }

    /// Topmost group above an object, or the object itself.
    pub fn root_of(&self, id: ObjectId) -> ObjectId {
        self.ancestors(id).last().map_or(id, |o| o.id)
    }

    pub fn is_shown(&self, id: ObjectId) -> bool {
        self.get(id).is_some_and(|o| o.visible) && self.ancestors(id).all(|o| o.visible)
    }

    pub fn is_locked(&self, id: ObjectId) -> bool {
        self.get(id).is_some_and(|o| o.locked) || self.ancestors(id).any(|o| o.locked)
    }

    pub fn world_matrix(&self, id: ObjectId) -> Mat4 {
        let own = self.get(id).map_or(Mat4::IDENTITY, |o| o.transform.matrix());
        self.ancestors(id).fold(own, |m, o| o.transform.matrix() * m)
    }

    pub(crate) fn parent_matrix(&self, parent: Option<ObjectId>) -> Mat4 {
        parent.map_or(Mat4::IDENTITY, |p| self.world_matrix(p))
    }

    /// Drops ids whose parent is also in the list, so edits do not apply twice.
    pub fn top_level(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        // Asked for many times in every picture, and most objects have nothing above them.
        let set = LazyCell::new(|| ids.iter().copied().collect::<HashSet<_>>());
        let is_top = |id: ObjectId| self.get(id).is_some() && !self.ancestors(id).any(|o| set.contains(&o.id));
        ids.iter().copied().filter(|&id| is_top(id)).collect()
    }
}
