//! The tool itself: what it copies, its line, and where the copies stand.

mod change;

use crate::scatter::Made;
use glam::{Mat4, Vec3};
use polyonga_core::along::LEAST_SPACING;
use polyonga_core::{Along, Document, Evaluator, ObjectId, Path, Session, Unit};
use polyonga_render::pick::Hit;
use std::collections::HashSet;
use std::ops::RangeInclusive;

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// One of the places.
    Place(usize),
    /// The middle between a place and the next one, where another one can be added.
    Between(usize),
}

pub struct AlongTool {
    /// What is copied, or the row that is changed.
    pub sources: Vec<ObjectId>,
    unit: Unit,
    /// Project revision that it was measured in.
    measured: u64,
    /// Lengths are those of the row, see [`Self::scale`].
    pub how: Along,
    /// Clicked places in the world.
    pub points: Vec<Vec3>,
    /// Where the next click would go.
    pub pointed: Option<Vec3>,
    /// Clicks add places to the end.
    pub adds: bool,
    pub hovered: Option<Spot>,
    /// Places that are dragged, two where a line that goes all around begins and ends.
    held: Vec<usize>,
    /// Whether there are copies for the places that are dragged.
    is_moved: bool,
    /// The line and its settings before each change.
    past: Vec<(Vec<Vec3>, Along)>,
    /// What was taken back, the last one at the end.
    future: Vec<(Vec<Vec3>, Along)>,
    /// The slider of the distance is moved, which is one change.
    is_sliding: bool,
    /// Row that existed before the tool was taken.
    row: Option<ObjectId>,
    /// Its line before any change.
    start: Option<(Vec<Vec3>, Along)>,
    /// Leads from the row to the world.
    space: Mat4,
    pub(super) made: Option<Made>,
}

impl AlongTool {
    pub(super) fn new(sources: Vec<ObjectId>, unit: Unit, session: &Session) -> Self {
        Self {
            sources,
            how: unit.usual(),
            unit,
            measured: session.revision(),
            points: Vec::new(),
            pointed: None,
            adds: true,
            hovered: None,
            held: Vec::new(),
            is_moved: false,
            past: Vec::new(),
            future: Vec::new(),
            is_sliding: false,
            row: None,
            start: None,
            space: Mat4::IDENTITY,
            made: None,
        }
    }

    /// Goes on with a row that was finished before.
    pub(super) fn of_row(group: ObjectId, session: &Session) -> Option<Self> {
        let row = session.doc().get(group)?.row.clone()?;
        let space = session.doc().world_matrix(group);
        let points: Vec<Vec3> = row.points.iter().map(|&p| space.transform_point3(p)).collect();
        Some(Self {
            how: row.how,
            start: Some((points.clone(), row.how)),
            points,
            adds: false,
            row: Some(group),
            space,
            ..Self::new(vec![group], row.unit.clone(), session)
        })
    }

    pub fn has_copies(&self) -> bool {
        self.made.is_some() || self.row.is_some()
    }

    pub fn is_old_row(&self) -> bool {
        self.row.is_some()
    }

    /// Objects that are no ground: what is copied, and the copies.
    pub fn is_own(&self, doc: &Document) -> HashSet<ObjectId> {
        let own: Vec<_> = self.sources.iter().copied().chain(self.made.as_ref().map(|m| m.group)).collect();
        doc.subtrees(&own)
    }

    fn path(&self) -> Path {
        Path::new(&self.own_points(self.points.iter().copied()), self.how.is_round)
    }

    /// Real length of a meter of the row, which is not one when the row was made larger.
    pub fn scale(&self) -> f32 {
        self.path().scale(&self.space)
    }

    /// Finds the place under the pointer. On the grid, only the height follows the surface.
    pub fn aim(&mut self, hit: Option<Hit>, ground: Option<Vec3>, grid: Option<f32>) {
        let (point, normal) = match hit {
            Some(hit) => (Some(hit.point), hit.normal),
            None => (ground, Vec3::Y),
        };
        self.pointed = point.map(|point| match grid.filter(|step| *step > 0.0) {
            Some(step) => {
                let axis = if normal.y.abs() > 0.35 { 1 } else { normal.abs().max_position() };
                let mut place = (point / step).round() * step;
                place[axis] = point[axis];
                place
            }
            None => point,
        });
    }

    /// The place that the next click would add.
    pub fn next(&self) -> Option<Vec3> {
        self.pointed.filter(|_| self.adds && !self.is_held())
    }

    fn own_points(&self, points: impl Iterator<Item = Vec3>) -> Vec<Vec3> {
        let to_row = self.space.inverse();
        points.map(|p| to_row.transform_point3(p)).collect()
    }

    /// The line so far, with the place under the pointer: its points in the world, and where
    /// copies would stand.
    pub fn preview(&self) -> (Vec<Vec3>, Vec<Vec3>) {
        let path = Path::new(&self.own_points(self.points.iter().copied().chain(self.next())), self.how.is_round);
        let places = self.how.places(&self.unit, &path).into_iter().map(|p| p.0);
        let to_world = |p: Vec3| self.space.transform_point3(p);
        (path.points.iter().map(|&p| to_world(p)).collect(), places.map(to_world).collect())
    }

    /// Where a place can be added between two others. None while clicks go to the end.
    pub fn middles(&self) -> Vec<Vec3> {
        let count = self.points.len().saturating_sub(1);
        if self.adds || self.is_held() || count == 0 {
            return Vec::new();
        }
        let line = self.path().points;
        let middle = |i: usize| {
            let at = (i as f32 + 0.5) / count as f32 * (line.len() - 1) as f32;
            let from = (at as usize).min(line.len().saturating_sub(2));
            let to = (from + 1).min(line.len() - 1);
            self.space.transform_point3(line[from].lerp(line[to], at - from as f32))
        };
        (0..count).map(middle).collect()
    }

    /// Length of the line in meters and the number of copies on it.
    pub fn sums(&self) -> (f32, usize) {
        let path = self.path();
        (path.length() * path.scale(&self.space), self.how.places(&self.unit, &path).len())
    }

    pub fn is_held(&self) -> bool {
        !self.held.is_empty()
    }

    /// Real distance between copies in meters.
    pub fn spacing(&self) -> f32 {
        self.how.spacing.max(LEAST_SPACING) * self.scale()
    }

    /// Real distances that make sense. The present one always does, or else a slider would
    /// change it. They stay the same while the slider is moved.
    pub fn spacings(&self) -> RangeInclusive<f32> {
        let first = self.past.last().filter(|_| self.is_sliding).map_or(self.how, |before| before.1);
        let (scale, first) = (self.scale(), first.spacing.max(LEAST_SPACING));
        (first * scale).min(0.05)..=first.max(self.unit.most_spacing()) * scale
    }

    /// Goes along with changes from elsewhere as long as there are no copies. Returns whether
    /// there still is something to work on.
    pub(super) fn follow(&mut self, session: &Session, evaluator: &mut Evaluator) -> bool {
        if self.sources.iter().any(|&id| session.doc().get(id).is_none()) {
            return false;
        }
        if let Some(made) = &self.made {
            return made.revision == session.revision();
        }
        if self.measured == session.revision() {
            return true;
        }
        if let Some(group) = self.row {
            let Some(new) = Self::of_row(group, session) else { return false };
            *self = Self { adds: self.adds, ..new };
            return true;
        }
        let Some(unit) = evaluator.unit(session.doc(), &self.sources) else { return false };
        if self.how.spacing == self.unit.touching(&self.how) {
            self.how.spacing = unit.touching(&self.how);
        }
        (self.unit, self.measured) = (unit, session.revision());
        // What was undone beyond the line has to come back first.
        self.future.clear();
        true
    }
}
