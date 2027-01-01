//! Shaping an object with brushes.

use glam::{Mat4, Vec3};
use polyonga_core::geometry::remesh::{area, estimate, suitable_detail};
use polyonga_core::geometry::sculpt::Settings;
use polyonga_core::geometry::{Axis, Brush, Plane, Sculptor, Shape};
use polyonga_core::{Document, Evaluated, Evaluator, Object, ObjectId, Session};
use std::sync::Arc;

pub struct Sculpt {
    pub id: ObjectId,
    pub brush: Brush,
    /// In meters.
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    pub symmetry: Option<Plane>,
    /// Length of the faces that an even surface gets, in meters.
    pub detail: f32,
    pub(crate) body: Body,
    pub(crate) stroke: Option<Stroke>,
    /// Place and normal of the surface below the pointer, in the space of the object.
    pub(crate) under: Option<(Vec3, Vec3)>,
}

/// The mesh that is being shaped. The project gets a copy after every stroke.
pub(crate) struct Body {
    pub sculptor: Sculptor,
    pub world: Mat4,
    /// Object that the sculptor started with.
    object: Arc<Object>,
    unit: Vec3,
    area: f32,
    /// Mesh of the object in the scene.
    pub shown: Arc<Evaluated>,
    /// Mesh whose copy on the graphics card gets the changes.
    pub on_card: Arc<Evaluated>,
    /// Faces that the graphics card does not know yet.
    pub changes: Vec<u32>,
}

/// What the pressed mouse button does until it is released.
pub(crate) enum Stroke {
    /// The last touched place, or none while the pointer is beside the object.
    Touch { settings: Settings, last: Option<(Vec3, Vec3)>, pointer: eframe::egui::Pos2 },
    /// Pulls the surface in the plane of the view through a place in the world.
    Grab { settings: Settings, from: Vec3, place: (Vec3, Vec3) },
}

impl Body {
    fn new(doc: &Document, id: ObjectId, evaluator: &mut Evaluator) -> Option<Self> {
        let object = doc.get(id)?.clone();
        let mesh = doc.plain_mesh(id)?.clone();
        let unit = doc.unit_lengths(id);
        let shown = evaluator.object(doc, id);
        Some(Self {
            area: area(&mesh, unit),
            sculptor: Sculptor::new(mesh, unit, object.smooth),
            world: doc.world_matrix(id),
            object,
            unit,
            on_card: shown.clone(),
            shown,
            changes: Vec::new(),
        })
    }

    pub fn note_changes(&mut self) {
        self.changes.extend(self.sculptor.take_changes());
        self.changes.sort_unstable();
        self.changes.dedup();
    }
}

impl Sculpt {
    /// Turns an object into a plain mesh and starts to shape it.
    pub fn start(session: &mut Session, id: ObjectId, evaluator: &mut Evaluator) -> Result<Self, String> {
        let evaluated = evaluator.finished(session.doc(), id);
        session.edit(|doc| doc.make_editable(id, &evaluated))?;
        session.selection = vec![id];
        let body = Body::new(session.doc(), id, evaluator).ok_or("the object has to be turned into a mesh first")?;
        let mut bounds = body.sculptor.mesh().bounds();
        (bounds.min, bounds.max) = (bounds.min * body.unit, bounds.max * body.unit);
        let round = |length: f32| (length * 100.0).round().max(1.0) / 100.0;
        Ok(Self {
            id,
            brush: Brush::default(),
            radius: round(bounds.size().max_element() * 0.15),
            strength: 0.5,
            symmetry: None,
            detail: suitable_detail(bounds),
            body,
            stroke: None,
            under: None,
        })
    }

    /// Follows changes of the project. False when there is nothing left to shape.
    pub fn sync(&mut self, session: &Session, evaluator: &mut Evaluator) -> bool {
        let doc = session.doc();
        let Some(object) = doc.get(self.id) else { return false };
        if session.selection != [self.id] || !doc.is_shown(self.id) || doc.plain_mesh(self.id).is_none() {
            return false;
        }
        let is_known = Arc::ptr_eq(object, &self.body.object) || object.same_geometry(&self.body.object);
        if is_known && doc.unit_lengths(self.id) == self.body.unit {
            self.body.object = object.clone();
            self.body.world = doc.world_matrix(self.id);
            return true;
        }
        // Undo or an AI tool changed the mesh, so a stroke that is not finished is lost.
        self.stroke = None;
        self.under = None;
        let Some(body) = Body::new(doc, self.id, evaluator) else { return false };
        self.body = body;
        true
    }

    pub fn set_symmetry(&mut self, axis: Option<Axis>) {
        self.symmetry = axis.map(|axis| Plane::best(self.body.sculptor.mesh(), axis));
    }

    /// Stores the finished stroke as one undo step.
    pub(crate) fn finish(&mut self, session: &mut Session, evaluator: &mut Evaluator) -> Result<(), String> {
        self.stroke = None;
        let body = &mut self.body;
        body.note_changes();
        let mesh = body.sculptor.mesh().clone();
        session.set_gesture(false);
        session.edit(|doc| {
            doc.get_mut(self.id)?.shape = Some(Shape::Mesh(mesh.into()));
            Ok(())
        })?;
        body.object = session.doc().require(self.id)?.clone();
        body.area = area(body.sculptor.mesh(), body.unit);
        if body.object.unwrap.is_some() {
            body.shown = evaluator.object(session.doc(), self.id);
            return Ok(());
        }
        let (mesh, normals) = (body.sculptor.mesh().clone(), body.sculptor.normals().cloned());
        // The same as evaluating the object, without computing everything again.
        body.shown = Arc::new(Evaluated::finished(mesh, body.shown.swatches.clone(), normals));
        evaluator.adopt(session.doc(), self.id, body.shown.clone());
        Ok(())
    }

    pub fn triangles(&self) -> usize {
        self.body.sculptor.mesh().triangle_count()
    }

    /// Triangles that an even surface is going to have.
    pub fn estimate(&self) -> usize {
        estimate(self.body.area, self.detail)
    }

    /// True when the faces are too large to show what the brush does.
    pub fn is_coarse(&self) -> bool {
        let typical = (self.body.area * 2.0 / self.triangles().max(1) as f32).sqrt();
        typical > self.radius * 0.5
    }
}
