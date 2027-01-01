//! Linked copies: objects that share their shape, their modifiers and everything below them.
//! Each one keeps its own place, name and colors.

mod follow;
mod merge;

use crate::document::Document;
use crate::object::ObjectId;
use crate::tree::Below;
use std::cell::LazyCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

/// The objects of a link, for every link.
type Groups = Vec<(u32, Vec<ObjectId>)>;

/// What is left of the links after tidying up.
#[derive(Default)]
pub(crate) struct Tidy {
    /// The links, those inside of others first. Links of one round do not hold each other.
    rounds: Vec<Groups>,
    /// Objects whose link has ended.
    ended: Vec<ObjectId>,
}

impl Document {
    /// The object itself or the closest one above it that has linked copies.
    pub fn linked_root(&self, id: ObjectId) -> Option<ObjectId> {
        self.get(id).into_iter().chain(self.ancestors(id)).find(|o| o.link.is_some()).map(|o| o.id)
    }

    /// All objects that change together with this one, which is one of them. Empty without
    /// linked copies.
    pub fn linked_with(&self, id: ObjectId) -> Vec<ObjectId> {
        let Some(link) = self.linked_root(id).and_then(|root| self.get(root)?.link) else { return Vec::new() };
        let all: Vec<_> = self.objects.iter().filter(|o| o.link == Some(link)).map(|o| o.id).collect();
        if all.len() > 1 { all } else { Vec::new() }
    }

    /// Copies objects so that a change of one also changes the others; returns the new
    /// top-level ids.
    pub fn duplicate_linked(&mut self, ids: &[ObjectId]) -> Result<Vec<ObjectId>> {
        let ids = self.top_level(ids);
        for &id in &ids {
            self.link(id)?;
        }
        self.copy_objects(&ids)
    }

    /// Lets copies follow an object from now on.
    pub(crate) fn link(&mut self, id: ObjectId) -> Result {
        if self.require(id)?.link.is_some() {
            return Ok(());
        }
        if self.subtree(id).into_iter().any(|id| self.get(id).is_some_and(|o| o.rig.is_some())) {
            return Err("a model with a skeleton cannot have linked copies".into());
        }
        let link = self.new_number()?;
        self.get_mut(id)?.link = Some(link);
        for part in self.subtree(id).into_iter().skip(1) {
            if self.require(part)?.part.is_none() {
                self.get_mut(part)?.part = Some(part.0);
            }
        }
        Ok(())
    }

    /// Lets objects go their own way again.
    pub fn unlink(&mut self, ids: &[ObjectId]) -> Result {
        let roots: HashSet<ObjectId> = ids.iter().filter_map(|&id| self.linked_root(id)).collect();
        if roots.is_empty() {
            return Err("this object has no linked copies".into());
        }
        roots.into_iter().try_for_each(|id| {
            self.get_mut(id)?.link = None;
            Ok(())
        })
    }

    /// A number that no object and no link has.
    pub(crate) fn new_number(&mut self) -> Result<u32> {
        let number = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or("the project has too many objects")?;
        Ok(number)
    }

    /// Passes a change of one linked object on to the others.
    pub(crate) fn sync_links(&mut self, before: &Document) -> Result {
        let Tidy { rounds, ended } = self.tidy_links()?;
        let groups: Groups = rounds.into_iter().flatten().collect();
        if groups.is_empty() {
            return Ok(());
        }
        // An object is not changed because the last one that it was linked with is gone.
        let mut without = None;
        if !ended.is_empty() {
            let doc = without.insert(before.clone());
            for id in ended.into_iter().filter(|id| before.get(*id).is_some()) {
                doc.get_mut(id)?.link = None;
            }
        }
        let before = without.as_ref().unwrap_or(before);
        let changed = self.changed_links(before);
        let is_old = |id: &&ObjectId| before.get(**id).is_some();
        let old_below = LazyCell::new(|| before.below());
        let mut has_other_objects = false;
        for (link, members) in &groups {
            let first_old = || members.iter().find(is_old).or(members.first());
            let has_new = !members.iter().all(|id| before.get(*id).is_some());
            let changed: Vec<ObjectId> = members.iter().copied().filter(|id| changed.contains(id)).collect();
            // Only these were equal before.
            let was_linked = |id: &&ObjectId| before.get(**id).is_some_and(|o| o.link == Some(*link));
            let source = changed.iter().find(was_linked).or(changed.first());
            let Some(&source) = source.or_else(|| first_old().filter(|_| has_new)) else { continue };
            if was_linked(&&source) {
                for &other in changed.iter().filter(was_linked).filter(|&&id| id != source) {
                    has_other_objects |= self.merge_changes(source, other, before, &old_below)?;
                }
            }
            has_other_objects |= self.pass_on(source, members, &self.below())?;
        }
        if has_other_objects {
            self.tidy_links()?;
        }
        Ok(())
    }

    /// Makes linked objects of a file equal and lets them share their meshes. Links that make
    /// no sense are dropped.
    pub(crate) fn validate_links(&mut self) -> Result {
        match self.tidy_links() {
            Ok(tidy) => {
                for groups in tidy.rounds {
                    let below = self.below();
                    for (_, members) in groups {
                        self.pass_on(members[0], &members, &below)?;
                    }
                }
                Ok(())
            }
            Err(_) => {
                let linked: Vec<_> = self.objects.iter().filter(|o| o.link.is_some()).map(|o| o.id).collect();
                linked.into_iter().try_for_each(|id| {
                    self.get_mut(id)?.link = None;
                    Ok(())
                })
            }
        }
    }

    /// Ends links that have only one object left, and gives every object below a linked one a
    /// number that tells which objects belong together.
    pub(crate) fn tidy_links(&mut self) -> Result<Tidy> {
        if self.objects.iter().all(|o| o.link.is_none() && o.part.is_none()) {
            return Ok(Tidy::default());
        }
        let below = self.below();
        let mut groups: BTreeMap<u32, Vec<ObjectId>> = BTreeMap::new();
        let mut ended = Vec::new();
        self.walk_links(&below, |id, link, above| match above.contains(&link) {
            // A linked copy that was put into another one would grow without an end.
            true => ended.push(id),
            false => groups.entry(link).or_default().push(id),
        });
        groups.retain(|_, members| {
            members.sort_unstable();
            if members.len() < 2 {
                ended.append(members);
            }
            !members.is_empty()
        });
        for &id in &ended {
            self.get_mut(id)?.link = None;
        }
        self.number_parts(&below)?;

        let mut inside: HashMap<u32, HashSet<u32>> = HashMap::new();
        self.walk_links(&below, |_, link, above| {
            above.iter().for_each(|&a| {
                inside.entry(a).or_default().insert(link);
            });
        });
        // Links without others inside come first, then those that only hold these.
        let mut rounds = Vec::new();
        while !groups.is_empty() {
            let is_open = |link: &u32| inside.get(link).is_some_and(|i| i.iter().any(|l| groups.contains_key(l)));
            let ready: Vec<u32> = groups.keys().copied().filter(|link| !is_open(link)).collect();
            if ready.is_empty() {
                return Err("a linked copy cannot be placed inside itself".into());
            }
            rounds.push(ready.into_iter().filter_map(|link| groups.remove_entry(&link)).collect());
        }
        Ok(Tidy { rounds, ended })
    }

    /// Calls `visit` for every object with a link, together with the links above it.
    fn walk_links(&self, below: &Below, mut visit: impl FnMut(ObjectId, u32, &[u32])) {
        let mut open: Vec<(ObjectId, Rc<Vec<u32>>)> = self.children(None).map(|o| (o.id, Rc::default())).collect();
        while let Some((id, mut above)) = open.pop() {
            if let Some(link) = self.get(id).and_then(|o| o.link) {
                visit(id, link, &above);
                Rc::make_mut(&mut above).push(link);
            }
            open.extend(below.get(&id).into_iter().flatten().map(|&child| (child, above.clone())));
        }
    }

    fn number_parts(&mut self, below: &Below) -> Result {
        let mut open: Vec<(ObjectId, bool)> = self.children(None).map(|o| (o.id, false)).collect();
        for &(id, _) in &open.clone() {
            self.set_part(id, None)?;
        }
        while let Some((id, is_inside)) = open.pop() {
            let is_inside = is_inside || self.require(id)?.link.is_some();
            let mut used = HashSet::new();
            let mut without = Vec::new();
            for &child in below.get(&id).into_iter().flatten() {
                open.push((child, is_inside));
                match self.require(child)?.part {
                    _ if !is_inside => self.set_part(child, None)?,
                    Some(part) if used.insert(part) => {}
                    _ => without.push(child),
                }
            }
            // Numbers that are in use stay with those that have them.
            for child in without {
                let mut part = child.0;
                while !used.insert(part) {
                    part = self.new_number()?;
                }
                self.set_part(child, Some(part))?;
            }
        }
        Ok(())
    }

    fn set_part(&mut self, id: ObjectId, part: Option<u32>) -> Result {
        if self.require(id)?.part != part {
            self.get_mut(id)?.part = part;
        }
        Ok(())
    }

    /// Linked objects that are different from before in something that they share.
    fn changed_links(&self, before: &Document) -> HashSet<ObjectId> {
        let mut out = HashSet::new();
        let mut mark = |id: Option<ObjectId>| {
            let Some(object) = id.and_then(|id| self.get(id)) else { return };
            out.extend(self.ancestors(object.id).chain([object]).filter(|o| o.link.is_some()).map(|o| o.id));
        };
        for object in &self.objects {
            let Some(old) = before.get(object.id) else {
                mark(object.parent);
                continue;
            };
            if Arc::ptr_eq(old, object) {
                continue;
            }
            if !old.same_form(object) {
                mark(Some(object.id));
            } else if !old.same_place(object) {
                mark(object.parent);
            }
            if old.parent != object.parent {
                mark(object.parent);
                mark(old.parent);
            }
        }
        before.objects.iter().filter(|o| self.get(o.id).is_none()).for_each(|o| mark(o.parent));
        out
    }
}
