//! Rows of copies that remember their line, so that it can be changed later.

use crate::along::{Along, Path, Unit};
use crate::document::Document;
use crate::object::{ObjectId, Transform};
use crate::scatter::MOST_OBJECTS;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Stands for copies that are linked with nothing any more.
const NO_LINK: u32 = 0;
/// Stands for a copy that is gone.
const NO_COPY: ObjectId = ObjectId(0);

/// The line of a group of copies, in the space of the group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub points: Vec<Vec3>,
    pub how: Along,
    pub unit: Unit,
    /// Link of the copies, for each object that stands at every place.
    links: Vec<u32>,
    /// The copies of all objects at the first place, then those at the next one. Some may be
    /// gone. Empty in files that do not know them yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    copies: Vec<ObjectId>,
}

impl Row {
    pub(crate) fn new(points: Vec<Vec3>, how: Along, unit: &Unit, links: Vec<u32>, copies: Vec<ObjectId>) -> Self {
        Self { points, how, unit: unit.without_ids(), links, copies }
    }

    /// Checks rows that come from files.
    pub(crate) fn is_sound(&self) -> bool {
        self.points.len() > 1
            && self.points.iter().all(|p| p.is_finite())
            && self.how.spacing.is_finite()
            && !self.links.is_empty()
            && self.links.len() == self.unit.worlds.len()
            && self.unit.is_sound()
    }

    /// Follows copies whose links got new numbers.
    pub(crate) fn renumber(&mut self, numbers: &HashMap<Option<u32>, u32>) {
        for link in &mut self.links {
            *link = numbers.get(&Some(*link)).copied().unwrap_or(NO_LINK);
        }
    }

    /// Lets a copied row use the objects that were copied with it.
    pub(crate) fn remap(&mut self, copies: &HashMap<ObjectId, ObjectId>) {
        for copy in &mut self.copies {
            *copy = copies.get(copy).copied().unwrap_or(NO_COPY);
        }
    }
}

impl Document {
    /// The object itself or the closest one above it that is a row along a line.
    pub fn row_of(&self, id: ObjectId) -> Option<(ObjectId, &Row)> {
        let all = self.get(id).into_iter().chain(self.ancestors(id));
        all.into_iter().find_map(|o| Some((o.id, o.row.as_deref()?)))
    }

    /// Puts the copies of a row along another line, whose points are in the space of the
    /// group. Copies that are there already stay the same objects and keep their colors, also
    /// when they are not linked any more. Gaps are filled.
    pub fn change_row(&mut self, group: ObjectId, points: &[Vec3], how: &Along) -> Result<(), String> {
        let row = self.require(group)?.row.as_deref().ok_or("this is no row along a line")?;
        let mut row = Row { points: points.to_vec(), how: *how, ..row.clone() };
        let places = how.checked_places(&row.unit, &Path::new(points, how.is_round))?;
        let objects = row.links.len();
        let mut copies = self.row_copies(group, &row);
        let models: Vec<_> = (0..objects).map(|i| self.row_model(group, &row, &copies, i)).collect();
        let count: usize = models.iter().flatten().map(|&id| self.subtree(id).len()).sum();
        if count * places.len() > MOST_OBJECTS {
            return Err("this would make too many objects; use fewer copies".into());
        }
        let wanted = places.len() * objects;
        let unwanted = copies.split_off(wanted.min(copies.len()));
        copies.resize(wanted, None);
        let mut sources = Vec::new();
        for (i, model) in models.into_iter().enumerate() {
            let mut own = copies.iter().skip(i).step_by(objects);
            if own.all(Option::is_some) {
                sources.push(Vec::new());
                continue;
            }
            let model = model.ok_or("there is no copy left that this row could be made of")?;
            let parts = self.copy_sources(&[model], 1)?.swap_remove(0).0;
            row.links[i] = parts[0].link.unwrap_or(NO_LINK);
            sources.push(parts);
        }
        self.delete(&unwanted.into_iter().flatten().collect::<Vec<_>>())?;
        row.copies.clear();
        let to_world = self.world_matrix(group);
        for (i, copy) in copies.into_iter().enumerate() {
            let (object, place) = (i % objects, places[i / objects]);
            let id = match copy {
                Some(id) => id,
                None => {
                    let id = self.add_copy(&sources[object], group)?;
                    let new = self.get_mut(id)?;
                    (new.visible, new.locked) = (true, false);
                    id
                }
            };
            let stand = row.unit.stand(how, object, place);
            if self.require(id)?.parent == Some(group) {
                self.set_transform(id, Transform::from_matrix(stand))?;
            } else {
                self.set_world_matrix(id, to_world * stand)?;
            }
            row.copies.push(id);
        }
        self.get_mut(group)?.row = Some(Arc::new(row));
        Ok(())
    }

    /// The copies of a row in the order of [`Row::copies`], without those that are gone.
    fn row_copies(&self, group: ObjectId, row: &Row) -> Vec<Option<ObjectId>> {
        if !row.copies.is_empty() {
            // Some can be in groups of their own. What was put below another copy belongs to it.
            let own: HashSet<ObjectId> = row.copies.iter().copied().collect();
            let is_free = |&id: &ObjectId| {
                let mut above = self.ancestors(id).take_while(|o| o.id != group);
                id != group && !above.any(|o| own.contains(&o.id))
            };
            let mut inside: HashSet<ObjectId> = self.subtree(group).into_iter().filter(is_free).collect();
            return row.copies.iter().map(|id| inside.take(id)).collect();
        }
        // Only the links tell which ones they are. Objects that share a link take turns.
        let mut inside: Vec<_> = self.children(Some(group)).map(|o| (o.id, o.link)).collect();
        let mut take = |link: Option<u32>| {
            let at = inside.iter().position(|o| o.1 == link)?;
            Some(inside.remove(at).0)
        };
        // The last one of all copies has lost its link.
        let mut copies: Vec<_> = row.links.iter().map(|&link| take(Some(link)).or_else(|| take(None))).collect();
        loop {
            let next: Vec<_> = row.links.iter().map(|&link| take(Some(link))).collect();
            if next.iter().all(Option::is_none) {
                return copies;
            }
            copies.extend(next);
        }
    }

    /// What new copies of one of the objects of a row are made of: its last copy that still
    /// has the link, or else anything that has it, or else any copy.
    fn row_model(&self, group: ObjectId, row: &Row, copies: &[Option<ObjectId>], object: usize) -> Option<ObjectId> {
        let is_linked = |id: &ObjectId| self.get(*id).is_some_and(|o| o.link == Some(row.links[object]));
        let own = || copies.iter().skip(object).step_by(row.links.len()).rev().copied().flatten();
        // When the row is a part of such an object, all of them contain the row.
        let is_inside = || is_linked(&group) || self.ancestors(group).any(|o| is_linked(&o.id));
        let elsewhere = || if is_inside() { None } else { self.objects.iter().map(|o| o.id).find(is_linked) };
        own().find(is_linked).or_else(elsewhere).or_else(|| own().next())
    }
}
