//! Brings together what one edit did to several objects of the same link.

use super::Result;
use super::follow::{Shared, tree};
use crate::document::Document;
use crate::object::{Object, ObjectId, ObjectModifier};
use crate::tree::Below;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Whether two new objects are the same, whatever their holes and copies are called.
fn is_equal(a: &Object, b: &Object) -> bool {
    let plain = |o: &Object| {
        let mut o = Object { link: None, ..o.clone() };
        for modifier in &mut o.modifiers {
            if let ObjectModifier::Boolean(b) = modifier {
                b.operand = ObjectId(0);
            }
        }
        if let Some(row) = &mut o.row {
            Arc::make_mut(row).remap(&HashMap::new());
        }
        o
    };
    if a.name != b.name || a.transform != b.transform || a.modifiers.len() != b.modifiers.len() {
        return false;
    }
    let (a, b) = (plain(a), plain(b));
    a.same_form(&b) && a.same_place(&b)
}

fn is_moved(old: &Object, new: &Object) -> bool {
    old.parent != new.parent || !old.same_place(new)
}

impl Document {
    /// Does to `source` what was done to `other`. Where both were changed, the source stays as
    /// it is. Tells whether objects were added, removed, moved below another or linked with others.
    pub(super) fn merge_changes(
        &mut self,
        source: ObjectId,
        other: ObjectId,
        before: &Document,
        old_below: &Below,
    ) -> Result<bool> {
        let below = self.below();
        let [from, to] = [other, source].map(|id| tree(id, &below));
        let [here, there] = [&to, &from].map(|ids| ids.iter().copied().collect::<HashSet<_>>());
        let mut twins = before.pair(&tree(other, old_below), &tree(source, old_below))?.twins;
        let is_same = |doc: &Self, id: &ObjectId| {
            let pair = before.get(*id).zip(doc.get(*id));
            pair.is_some_and(|(a, b)| Arc::ptr_eq(a, b) || a.same_form(b) && !is_moved(a, b))
        };
        // Nothing that was changed gets lost, and nothing that only went along with its parent.
        let mut lost = HashSet::from([other]);
        let mut gone = Vec::new();
        for id in tree(other, old_below) {
            let parent = before.require(id)?.parent;
            let went_alone = parent.is_some_and(|p| there.contains(&p) || lost.contains(&p));
            let Some(&twin) = twins.get(&id).filter(|_| went_alone && !there.contains(&id)) else { continue };
            if here.contains(&twin) && tree(twin, &below).iter().all(|id| is_same(self, id)) {
                lost.insert(id);
                gone.push(twin);
            }
        }
        // What left the source is only added again when something happened to it here.
        let left: HashSet<ObjectId> =
            twins.iter().filter(|(_, twin)| !here.contains(twin)).map(|(&id, _)| id).collect();
        twins.retain(|_, twin| here.contains(twin));
        let is_removed =
            |doc: &Self, id: ObjectId| left.contains(&id) && tree(id, &below).iter().all(|id| is_same(doc, id));

        let now = self.pair(&from, &to)?.twins;
        let mut used = HashSet::new();
        let mut added = HashSet::new();
        for &id in &from {
            if twins.contains_key(&id) {
                continue;
            }
            let object = self.require(id)?.clone();
            if !object.parent.is_some_and(|p| added.contains(&p)) && is_removed(self, id) {
                continue;
            }
            let Some(parent) = object.parent.and_then(|p| twins.get(&p)).copied() else { continue };
            // The same may have been added to both.
            let is_new = |twin: &ObjectId| before.get(*twin).is_none() && !used.contains(twin);
            let is_twin = |o: &&ObjectId| is_new(o) && self.get(**o).is_some_and(|o| is_equal(o, &object));
            let equal = || below.get(&parent)?.iter().find(is_twin).copied();
            let twin = match now.get(&id).copied().filter(is_new).or_else(equal) {
                Some(twin) => {
                    // So that they are also found later.
                    let part = self.require(twin)?.part;
                    self.get_mut(id)?.part = part;
                    twin
                }
                None => {
                    added.insert(id);
                    self.add_twin(&object, Some(parent))?
                }
            };
            used.insert(twin);
            twins.insert(id, twin);
        }

        let mut is_other = !added.is_empty() || !gone.is_empty();
        for &id in &from {
            let Some(&twin) = twins.get(&id) else { continue };
            if added.contains(&id) {
                self.copy_shared(id, &twins, Shared { form: true, place: true })?;
                continue;
            }
            let known = before.get(id).zip(before.get(twin)).filter(|_| here.contains(&twin));
            let Some((old, old_twin)) = known else { continue };
            let (object, own) = (self.require(id)?.clone(), self.require(twin)?.clone());
            let form = !old.same_form(&object) && old_twin.same_form(&own);
            let mut place = id != other && is_moved(old, &object) && !is_moved(old_twin, &own);
            if place && old.parent != object.parent {
                let parent = object.parent.and_then(|p| twins.get(&p));
                place = parent.is_some_and(|p| !self.subtree(twin).contains(p));
                is_other |= place;
            }
            is_other |= place && own.link != object.link;
            if form || place {
                self.copy_shared(id, &twins, Shared { form, place })?;
            }
        }
        self.delete(&gone)?;
        Ok(is_other)
    }
}
