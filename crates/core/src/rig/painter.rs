//! Painting how much the bones move a model. All parts are painted together at rest.

use super::hand::HandWeights;
use super::{BoneId, Result, Rig};
use crate::document::Document;
use crate::eval::{Evaluated, Evaluator};
use crate::object::ObjectId;
use glam::{Mat4, Vec3};
use polyonga_geometry::rig::{WeightBrush, WeightPainter, WeightSpot, WeightTarget, WeightTool, Weights, corners_at};
use std::sync::Arc;

struct Part {
    id: ObjectId,
    mesh: Arc<Evaluated>,
    place: Mat4,
    weights: Arc<Weights>,
}

/// Settings of the weight brush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightStroke {
    pub tool: WeightTool,
    pub bone: BoneId,
    /// In meters.
    pub radius: f32,
    pub strength: f32,
    pub softness: f32,
    /// Also paints the other side, for the bone there.
    pub both_sides: bool,
}

pub struct RigPainter {
    pub root: ObjectId,
    parts: Vec<Part>,
    painter: WeightPainter,
}

impl RigPainter {
    /// Prepares all visible parts below the object with the skeleton.
    pub fn new(doc: &Document, root: ObjectId, evaluator: &mut Evaluator) -> Result<Self> {
        let parts = parts(doc, root, evaluator)?;
        if parts.is_empty() {
            return Err("there is no visible shape for a skeleton".into());
        }
        let surface = |part: &Part| {
            let mut mesh = part.mesh.mesh.clone();
            mesh.sharp.clear();
            mesh.transform(part.place);
            mesh
        };
        let painter = WeightPainter::new(parts.iter().map(|p| (surface(p), &*p.weights)).collect());
        Ok(Self { root, parts, painter })
    }

    /// False when the model or its weights were changed by something else.
    pub fn is_current(&self, doc: &Document, evaluator: &mut Evaluator) -> bool {
        let is_same = |(a, b): (&Part, &Part)| {
            (a.id, a.place) == (b.id, b.place) && Arc::ptr_eq(&a.mesh, &b.mesh) && Arc::ptr_eq(&a.weights, &b.weights)
        };
        parts(doc, self.root, evaluator)
            .is_ok_and(|now| now.len() == self.parts.len() && now.iter().zip(&self.parts).all(is_same))
    }

    pub fn parts(&self) -> impl Iterator<Item = ObjectId> {
        self.parts.iter().map(|p| p.id)
    }

    /// A place on a face of a part as it is shown, which may be bent by the pose.
    pub fn spot(&self, id: ObjectId, shown: &Evaluated, face: usize, point: Vec3) -> Option<WeightSpot> {
        let part = self.parts.iter().position(|p| p.id == id)?;
        let is_same = shown.mesh.faces.len() == self.parts[part].mesh.mesh.faces.len();
        let corners = corners_at(&shown.mesh, face, point).filter(|_| is_same)?;
        Some(self.painter.spot(part, face, corners))
    }

    /// The closest place of the model at rest, in the space of the skeleton.
    pub fn closest(&self, point: Vec3) -> Option<WeightSpot> {
        self.painter.closest(point)
    }

    pub fn stroke(
        &mut self,
        rig: &Rig,
        unit: Vec3,
        stroke: &WeightStroke,
        from: &WeightSpot,
        to: &WeightSpot,
    ) -> Result {
        let target = |id: BoneId| -> Result<WeightTarget> {
            let bone = rig.require(id)?;
            Ok(WeightTarget { bone: bone as u16, rest: rig.parent_index(bone).map(|p| p as u16) })
        };
        let twin = rig.twin(stroke.bone).map_or(stroke.bone, |t| t.id);
        let brush = WeightBrush {
            tool: stroke.tool,
            target: target(stroke.bone)?,
            radius: stroke.radius,
            strength: stroke.strength.clamp(0.0, 1.0),
            softness: stroke.softness.clamp(0.0, 1.0),
            mirror: if stroke.both_sides { Some((rig.middle * unit.x, target(twin)?)) } else { None },
        };
        self.painter.stroke(&brush, from, to);
        Ok(())
    }

    /// Paints along places in the space of the skeleton, each moved to the closest surface.
    pub fn line(&mut self, rig: &Rig, unit: Vec3, stroke: &WeightStroke, points: &[Vec3]) -> Result {
        let is_sound = stroke.radius.is_finite() && stroke.radius > 0.0 && points.iter().all(|p| p.is_finite());
        let (Some(&first), true) = (points.first(), is_sound) else {
            return Err("a stroke needs points and a radius".into());
        };
        let Some(mut last) = self.closest(first) else { return Ok(()) };
        self.stroke(rig, unit, stroke, &last, &last)?;
        for pair in points.windows(2) {
            // Follows the surface between places that are far apart.
            let steps = (pair[0].distance(pair[1]) / (stroke.radius * 0.5)).ceil().clamp(1.0, 200.0) as usize;
            for i in 1..=steps {
                let Some(to) = self.closest(pair[0].lerp(pair[1], i as f32 / steps as f32)) else { continue };
                let is_near = last.place.distance(to.place) < stroke.radius * 2.0;
                self.stroke(rig, unit, stroke, if is_near { &last } else { &to }, &to)?;
                last = to;
            }
        }
        Ok(())
    }

    /// Share of a bone, given by its place in the skeleton, at a point of a part.
    pub fn share(&self, id: ObjectId, point: u32, bone: u16) -> f32 {
        let part = self.parts.iter().position(|p| p.id == id);
        part.map_or(0.0, |part| self.painter.share(part, point, bone))
    }

    /// Parts and their faces that changed since the last call.
    pub fn take_changes(&mut self) -> Vec<(ObjectId, Vec<u32>)> {
        let changes = self.painter.take_changes().into_iter();
        changes.map(|(part, faces)| (self.parts[part].id, faces)).collect()
    }

    /// Ends the stroke. Tells whether [`Self::store`] has something to do.
    pub fn finish(&mut self) -> Vec<ObjectId> {
        self.painter.finish().into_iter().map(|part| self.parts[part].id).collect()
    }

    /// Puts the weights of some parts into the project.
    pub fn store(&self, doc: &mut Document, ids: &[ObjectId]) -> Result {
        let rig = doc.require(self.root)?.rig.clone().ok_or("this object has no skeleton")?;
        for (i, part) in self.parts.iter().enumerate().filter(|(_, p)| ids.contains(&p.id)) {
            let object = doc.get_mut(part.id)?;
            let before = object.weights.take();
            let new = HandWeights::new(&part.mesh.mesh, &self.painter.weights(i), &rig, before.as_deref());
            (object.weights, object.follows) = (Some(Arc::new(new)), None);
        }
        Ok(())
    }

    /// Goes on with what was stored, without preparing everything again.
    pub fn keep(&mut self, doc: &Document, evaluator: &mut Evaluator) {
        for part in &mut self.parts {
            part.weights = evaluator.weights(doc, part.id).unwrap_or_else(|| part.weights.clone());
        }
    }
}

fn parts(doc: &Document, root: ObjectId, evaluator: &mut Evaluator) -> Result<Vec<Part>> {
    let to_rig = doc.rig_space(root).to_world.inverse();
    let below = doc.subtree(root);
    let mut out = Vec::new();
    for shown in evaluator.rest_scene(doc) {
        let is_free = !shown.is_operand && below.contains(&shown.id) && !doc.require(shown.id)?.locked;
        if !is_free || shown.mesh.mesh.faces.is_empty() {
            continue;
        }
        let Some(weights) = evaluator.weights(doc, shown.id) else { continue };
        out.push(Part { id: shown.id, place: to_rig * shown.world, mesh: shown.mesh, weights });
    }
    Ok(out)
}
