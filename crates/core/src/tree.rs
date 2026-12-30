//! Which object holds which, and what follows from that.

use crate::document::Document;
use crate::object::{Object, ObjectId};
use glam::Mat4;
use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

impl Document {
    pub fn children(&self, parent: Option<ObjectId>) -> impl Iterator<Item = &Arc<Object>> {
        self.objects.iter().filter(move |o| o.parent == parent)
    }

    /// The object and everything below it, parents first.
    pub fn subtree(&self, id: ObjectId) -> Vec<ObjectId> {
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            out.extend(self.children(Some(out[i])).map(|o| o.id));
            i += 1;
        }
        out
    }

    /// The objects and everything below them.
    pub fn subtrees(&self, ids: &[ObjectId]) -> HashSet<ObjectId> {
        let mut children: HashMap<ObjectId, Vec<ObjectId>> = HashMap::new();
        for object in &self.objects {
            if let Some(parent) = object.parent {
                children.entry(parent).or_default().push(object.id);
            }
        }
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
