//! Painting a picture on an object with brushes.

use glam::{Mat4, Vec3};
use polyonga_core::geometry::paint::{Area, Paint, PaintTool, Painter, Spot};
use polyonga_core::geometry::{Axis, Plane};
use polyonga_core::palette::Rgb;
use polyonga_core::{Document, Evaluated, Evaluator, ObjectId, Pattern, Picture, Session, Texture, Unwrap};
use std::ops::RangeInclusive;
use std::sync::Arc;

pub struct Painting {
    pub id: ObjectId,
    pub tool: PaintTool,
    pub color: Rgb,
    /// In meters.
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// Part of the radius over which the edge fades out, from 0 to 1.
    pub softness: f32,
    pub symmetry: Option<Plane>,
    pub(crate) body: Body,
    pub(crate) stroke: Option<Stroke>,
    /// Surface below the pointer.
    pub(crate) under: Option<Spot>,
}

/// The picture that is being painted. The project gets a copy after every stroke.
pub(crate) struct Body {
    pub painter: Painter,
    pub world: Mat4,
    pub mesh: Arc<Evaluated>,
    unit: Vec3,
    /// Longest side in meters.
    size: f32,
    /// Picture of the object in the project.
    pub picture: Arc<Picture>,
    pub on_card: Copy,
    pub in_uv_view: Copy,
    /// Whether the project has everything that was painted.
    pub is_stored: bool,
    /// Tells apart what different bodies drew.
    pub token: Arc<()>,
}

/// A copy of the picture somewhere else, which gets only the changes.
pub(crate) struct Copy {
    /// Picture that the copy was made of.
    pub picture: Arc<Picture>,
    pub changes: Option<Area>,
    /// Rows of the changes that are still to be copied, and the one to go on with.
    rows: (usize, usize),
}

impl Copy {
    /// Next part of the changes with about this many pixels at most, so that a large brush does not
    /// hold up a single frame. Goes around, because a stroke can change all rows again meanwhile.
    pub fn take_part(&mut self, pixels: usize) -> Option<Area> {
        let Area { min, max } = self.changes?;
        let (left, next) = self.rows;
        let from = if (min[1]..max[1]).contains(&next) { next } else { min[1] };
        let count = (pixels / (max[0] - min[0]).max(1)).max(1).min(max[1] - from);
        self.rows = (left.saturating_sub(count), from + count);
        if self.rows.0 == 0 {
            self.changes = None;
        }
        Some(Area { min: [min[0], from], max: [max[0], from + count] })
    }
}

/// What the pressed mouse button does until it is released.
pub(crate) struct Stroke {
    pub paint: Paint,
    /// The last touched place, or none while the pointer is beside the object.
    pub last: Option<Spot>,
    pub pointer: eframe::egui::Pos2,
}

/// Picture of an object that can be painted as it is.
fn canvas(doc: &Document, id: ObjectId) -> Option<&Arc<Picture>> {
    let object = doc.get(id)?;
    let painted = object.painted.as_ref()?;
    let is_shown = object.texture == Some(Texture::new(Pattern::Image(painted.picture)));
    doc.image(painted.picture).filter(|_| is_shown)
}

impl Body {
    fn new(doc: &Document, id: ObjectId, evaluator: &mut Evaluator) -> Result<Self, String> {
        let mesh = evaluator.object(doc, id);
        let picture = canvas(doc, id).ok_or("the object has no picture to paint on")?.clone();
        let unit = doc.unit_lengths(id);
        let copy = || Copy { picture: picture.clone(), changes: None, rows: (0, 0) };
        Ok(Self {
            painter: doc.painter(id, &mesh)?,
            world: doc.world_matrix(id),
            unit,
            size: (mesh.mesh.bounds().size() * unit).max_element(),
            mesh,
            on_card: copy(),
            in_uv_view: copy(),
            is_stored: true,
            picture,
            token: Arc::default(),
        })
    }

    pub fn note_changes(&mut self) {
        let Some(area) = self.painter.take_changes() else { return };
        self.is_stored = false;
        for copy in [&mut self.on_card, &mut self.in_uv_view] {
            let area = copy.changes.map_or(area, |old| old.union(area));
            copy.changes = Some(area);
            copy.rows.0 = area.max[1] - area.min[1];
        }
    }
}

impl Painting {
    /// Gives an object a picture that can be painted, if it has none, and starts to paint it.
    pub fn start(
        session: &mut Session,
        id: ObjectId,
        plan: Unwrap,
        color: Rgb,
        evaluator: &mut Evaluator,
    ) -> Result<Self, String> {
        session.edit(|doc| doc.begin_paint(id, plan, evaluator))?;
        session.selection = vec![id];
        let body = Body::new(session.doc(), id, evaluator)?;
        Ok(Self {
            id,
            tool: PaintTool::default(),
            color,
            radius: (body.size * 8.0).round().max(1.0) / 100.0,
            strength: 1.0,
            softness: 0.4,
            symmetry: None,
            body,
            stroke: None,
            under: None,
        })
    }

    /// Follows changes of the project. False when there is nothing left to paint.
    pub fn sync(&mut self, session: &Session, evaluator: &mut Evaluator) -> bool {
        let doc = session.doc();
        let Some(picture) = canvas(doc, self.id) else { return false };
        if session.selection != [self.id] || !doc.is_shown(self.id) || doc.is_locked(self.id) {
            return false;
        }
        let mesh = evaluator.object(doc, self.id);
        let is_same = Arc::ptr_eq(picture, &self.body.picture) && Arc::ptr_eq(&mesh, &self.body.mesh);
        if is_same && doc.unit_lengths(self.id) == self.body.unit {
            self.body.world = doc.world_matrix(self.id);
            return true;
        }
        // Undo or an AI tool changed something, so a stroke that is not finished is lost.
        self.stroke = None;
        self.under = None;
        let Ok(body) = Body::new(doc, self.id, evaluator) else { return false };
        self.body = body;
        true
    }

    /// Radii that make sense for the object.
    pub fn sizes(&self) -> RangeInclusive<f32> {
        let least = (self.body.size * 0.005).max(0.001);
        least..=self.body.size.max(least * 10.0)
    }

    pub fn set_symmetry(&mut self, axis: Option<Axis>) {
        self.symmetry = axis.map(|axis| Plane::best(&self.body.mesh.mesh, axis));
    }

    pub(crate) fn paint(&self) -> Paint {
        let Self { tool, color, radius, strength, softness, symmetry: plane, .. } = *self;
        Paint { tool, color: color.0, radius, strength, softness, plane }
    }

    /// Stores the finished stroke as one undo step.
    pub(crate) fn finish(&mut self, session: &mut Session) -> Result<(), String> {
        self.stroke = None;
        let body = &mut self.body;
        body.note_changes();
        if !body.painter.finish() {
            body.is_stored = true;
            return Ok(());
        }
        session.set_gesture(false);
        session.edit(|doc| doc.set_paint(self.id, body.painter.pixels()))?;
        body.picture = canvas(session.doc(), self.id).ok_or("a picture is missing")?.clone();
        body.is_stored = true;
        Ok(())
    }
}
