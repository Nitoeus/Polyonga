//! Changes of the line: clicking, dragging and removing places, and other settings.

use super::{AlongTool, Spot};
use crate::i18n::I18n;
use crate::scatter::Made;
use glam::Vec3;
use polyonga_core::{Along, Document, Session};

/// Most changes of the line that can be taken back.
const MOST_STEPS: usize = 200;

impl AlongTool {
    /// Whether the line goes all around, so that its first and last place are one corner.
    fn is_closed(&self) -> bool {
        self.points.len() > 2 && self.points[0].distance(self.points[self.points.len() - 1]) < 1e-3
    }

    fn is_end(&self, place: usize) -> bool {
        place == 0 || place + 1 == self.points.len()
    }

    /// Adds the place under the pointer to the end.
    pub fn click(&mut self, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let Some(point) = self.next() else { return Ok(()) };
        if self.points.last().is_some_and(|last| last.distance(point) < 1e-3) {
            return Ok(());
        }
        let points = self.points.iter().copied().chain([point]).collect();
        self.change_line(points, session, i18n)
    }

    /// The line with another place in the middle between two others.
    fn with_middle(&self, i: usize) -> Option<Vec<Vec3>> {
        let mut points = self.points.clone();
        points.insert(i + 1, *self.middles().get(i)?);
        Some(points)
    }

    /// Takes a place, or a new one between two others, to drag it.
    pub fn grab(&mut self, spot: Spot) {
        let place = match spot {
            Spot::Place(i) => i,
            Spot::Between(i) => i + 1,
        };
        let held = match spot {
            Spot::Place(_) if self.is_closed() && self.is_end(place) => vec![0, self.points.len() - 1],
            _ => vec![place],
        };
        let points = match spot {
            Spot::Place(_) => self.points.clone(),
            Spot::Between(i) => {
                let Some(points) = self.with_middle(i) else { return };
                points
            }
        };
        self.push((self.points.clone(), self.how));
        (self.points, self.held, self.is_moved) = (points, held, false);
        self.hovered = Some(Spot::Place(place));
    }

    /// Moves the place that is held to the pointer. Where that is impossible, it stays.
    pub fn drag(&mut self, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let (Some(&first), Some(point)) = (self.held.first(), self.pointed) else { return Ok(()) };
        if self.points[first].distance(point) < 1e-4 {
            return Ok(());
        }
        let mut points = self.points.clone();
        self.held.iter().for_each(|&i| points[i] = point);
        self.set(points, self.how, session, i18n)?;
        self.is_moved = true;
        Ok(())
    }

    /// Ends dragging. A place that was not moved leaves everything as it was.
    pub fn release(&mut self) {
        if std::mem::take(&mut self.held).is_empty() {
            return;
        }
        let is_same = |before: &mut (Vec<Vec3>, Along)| before.0 == self.points && before.1 == self.how;
        if let Some((points, _)) = self.past.pop_if(|before| !self.is_moved || is_same(before)) {
            self.points = points;
        } else {
            self.future.clear();
        }
    }

    /// Adds a place between two others without dragging it.
    pub fn split(&mut self, spot: Spot, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let Spot::Between(i) = spot else { return Ok(()) };
        let Some(points) = self.with_middle(i) else { return Ok(()) };
        self.change_line(points, session, i18n)
    }

    /// Removes the place under the pointer, or else the last one.
    pub fn remove(&mut self, session: &mut Session, i18n: I18n) -> Result<(), String> {
        if self.points.is_empty() || self.is_held() {
            return Ok(());
        }
        let is_closed = self.is_closed();
        let hovered = if let Some(Spot::Place(i)) = self.hovered { Some(i) } else { None };
        // While drawing, the corner where the line was closed is the last click.
        let hovered = hovered.filter(|&i| i < self.points.len() && !(self.adds && is_closed && self.is_end(i)));
        let mut points = self.points.clone();
        if hovered.is_none() || is_closed {
            points.pop();
        }
        if let Some(i) = hovered {
            points.remove(if is_closed { i % points.len() } else { i });
            // What goes all around still does so, unless only one side is left.
            if is_closed && points.len() > 2 {
                points.push(points[0]);
            }
        }
        if self.row.is_some() && points.len() < 2 {
            return Err("a line needs at least two places".into());
        }
        self.change_line(points, session, i18n)?;
        self.hovered = None;
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty() && !self.is_held()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty() && !self.is_held()
    }

    /// Takes the last change of the line or its settings back.
    pub fn undo(&mut self, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let Some((points, how)) = self.past.pop() else { return Ok(()) };
        let now = (self.points.clone(), self.how);
        (self.hovered, self.is_sliding) = (None, false);
        self.set(points, how, session, i18n)?;
        self.future.push(now);
        Ok(())
    }

    /// Brings back what was taken back last.
    pub fn redo(&mut self, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let Some((points, how)) = self.future.pop() else { return Ok(()) };
        let now = (self.points.clone(), self.how);
        (self.hovered, self.is_sliding) = (None, false);
        self.set(points, how, session, i18n)?;
        self.push(now);
        Ok(())
    }

    fn remember(&mut self, before: (Vec<Vec3>, Along)) {
        self.future.clear();
        self.push(before);
    }

    fn push(&mut self, before: (Vec<Vec3>, Along)) {
        if self.past.len() == MOST_STEPS {
            self.past.remove(0);
        }
        self.past.push(before);
    }

    fn change_line(&mut self, points: Vec<Vec3>, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let before = (self.points.clone(), self.how);
        self.set(points, self.how, session, i18n)?;
        self.remember(before);
        Ok(())
    }

    /// Takes another line and other settings together with the copies, or nothing of it when
    /// they are impossible.
    fn set(&mut self, points: Vec<Vec3>, how: Along, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let points = std::mem::replace(&mut self.points, points);
        let how = std::mem::replace(&mut self.how, how);
        let result = self.make(session, i18n);
        if result.is_err() {
            (self.points, self.how) = (points, how);
        }
        result
    }

    /// Makes the copies along the line, instead of any earlier ones.
    pub fn make(&mut self, session: &mut Session, i18n: I18n) -> Result<(), String> {
        if self.points.len() < 2 {
            // Nothing else could begin the line again.
            self.adds = true;
            self.take_back(session);
            return Ok(());
        }
        if self.start.as_ref().is_some_and(|start| start.0 == self.points && start.1 == self.how) {
            // Exactly as it was, without a step to undo.
            self.take_back(session);
            return Ok(());
        }
        let points = self.own_points(self.points.iter().copied());
        let change = |doc: &mut Document| match self.row {
            Some(group) => doc.change_row(group, &points, &self.how).map(|()| group),
            None => {
                let first = self.sources.first().and_then(|&id| doc.get(id)).map_or("", |o| o.name.as_str());
                let name = format!("{}: {first}", i18n.t("along.group"));
                doc.along(&self.unit, &points, &self.how, &name)
            }
        };
        self.made = Made::again(self.made.as_ref(), session, change)?;
        Ok(())
    }

    fn take_back(&mut self, session: &mut Session) {
        if let Some(made) = self.made.take() {
            made.take_back(session);
            self.measured = session.revision();
        }
    }

    /// Changes the settings together with the copies. Impossible ones are not taken over.
    pub fn change(&mut self, mut how: Along, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let before = self.how;
        let is_distance = how == Along { spacing: how.spacing, ..before };
        if before.spacing == how.spacing && before.spacing == self.unit.touching(&before) {
            // Copies that touch each other go on doing so.
            how.spacing = self.unit.touching(&how);
        }
        self.set(self.points.clone(), how, session, i18n)?;
        if self.is_held() {
            // One change together with the place that is dragged.
            self.is_moved = true;
        } else if !(self.is_sliding && is_distance) {
            self.remember((self.points.clone(), before));
        }
        self.is_sliding = is_distance && !self.is_held();
        Ok(())
    }

    /// The next change of the distance can be taken back on its own.
    pub fn end_sliding(&mut self) {
        self.is_sliding = false;
    }
}
