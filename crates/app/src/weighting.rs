//! Painting how much every bone moves the model.

use crate::editor::Editor;
use crate::rigging::RigMode;
use crate::workspace::Workspace;
use eframe::egui::Pos2;
use glam::Vec3;
use polyonga_core::geometry::Uvs;
use polyonga_core::geometry::rig::{WeightSpot, WeightTool};
use polyonga_core::rig::{RigPainter, WeightStroke};
use polyonga_core::{BoneId, Evaluated, ObjectId, Rig, Session};
use polyonga_render::weights::{colored, place};
use std::sync::Arc;

pub struct Weighting {
    pub tool: WeightTool,
    /// In meters.
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// Part of the radius over which the edge fades out, from 0 to 1.
    pub softness: f32,
    /// Strokes are repeated on the other side.
    pub is_symmetric: bool,
    pub(crate) body: Option<Body>,
    pub(crate) stroke: Option<Stroke>,
    /// Surface below the pointer.
    pub(crate) under: Option<Under>,
    /// Model that the radius was chosen for.
    sized_for: Option<ObjectId>,
}

impl Default for Weighting {
    fn default() -> Self {
        Self {
            tool: WeightTool::default(),
            radius: 0.1,
            strength: 0.5,
            softness: 0.6,
            is_symmetric: true,
            body: None,
            stroke: None,
            under: None,
            sized_for: None,
        }
    }
}

/// The model that is painted. The project gets its weights after every stroke.
pub(crate) struct Body {
    pub painter: RigPainter,
    pub rig: Arc<Rig>,
    /// State of the project that this belongs to.
    pub revision: u64,
    pub views: Vec<WeightView>,
}

/// A part with colors that show the weights of one bone.
pub(crate) struct WeightView {
    pub id: ObjectId,
    /// Mesh as it is shown without these colors.
    pub source: Arc<Evaluated>,
    pub bone: Option<u16>,
    /// Swatch below the colors.
    pub swatch: u16,
    pub shown: Arc<Evaluated>,
    pub uvs: Uvs,
    /// Faces that the graphics card does not show yet.
    pub changes: Vec<u32>,
    /// Set while the graphics card is ahead of `shown`.
    pub is_ahead: bool,
}

/// What the pressed mouse button does until it is released.
pub(crate) struct Stroke {
    pub settings: WeightStroke,
    /// The last touched place, or none while the pointer is beside the model.
    pub last: Option<WeightSpot>,
    pub pointer: Pos2,
}

#[derive(Clone, Copy)]
pub(crate) struct Under {
    pub id: ObjectId,
    pub face: usize,
    /// On the model at rest.
    pub spot: WeightSpot,
    /// In the world, where it is shown.
    pub place: Vec3,
    pub normal: Vec3,
}

impl WeightView {
    pub fn new(id: ObjectId, source: &Arc<Evaluated>, painter: &RigPainter, bone: Option<u16>, swatch: u16) -> Self {
        let share = |v: u32| place(bone.map_or(0.0, |bone| painter.share(id, v, bone)));
        let uvs = Uvs::by_vertex(&source.mesh, share);
        let shown = colored(source, swatch, uvs.clone());
        Self { id, source: source.clone(), bone, swatch, shown, uvs, changes: Vec::new(), is_ahead: false }
    }

    /// Follows a stroke. Returns the sorted faces that changed.
    pub fn update(&mut self, painter: &RigPainter) -> Vec<u32> {
        let mut faces = std::mem::take(&mut self.changes);
        faces.sort_unstable();
        faces.dedup();
        let (id, bone) = (self.id, self.bone);
        let share = |v: u32| place(bone.map_or(0.0, |bone| painter.share(id, v, bone)));
        self.uvs.place(&self.source.mesh, &faces, share);
        self.is_ahead = true;
        faces
    }

    /// Makes `shown` what the graphics card has already. Returns the one before.
    pub fn catch_up(&mut self) -> Arc<Evaluated> {
        self.is_ahead = false;
        std::mem::replace(&mut self.shown, colored(&self.source, self.swatch, self.uvs.clone()))
    }
}

impl Weighting {
    pub fn leave(&mut self) {
        (self.body, self.stroke, self.under) = (None, None, None);
    }

    /// The stroke of the brush for a bone, with another tool while keys are held.
    pub(crate) fn settings(&self, bone: BoneId, is_opposite: bool, is_smooth: bool) -> WeightStroke {
        let tool = match self.tool {
            _ if is_smooth => WeightTool::Smooth,
            WeightTool::Add if is_opposite => WeightTool::Subtract,
            WeightTool::Subtract if is_opposite => WeightTool::Add,
            tool => tool,
        };
        let Self { radius, strength, softness, is_symmetric: both_sides, .. } = *self;
        WeightStroke { tool, bone, radius, strength, softness, both_sides }
    }

    /// Paints between two places and remembers which faces changed.
    pub(crate) fn touch(&mut self, unit: Vec3, from: &WeightSpot, to: &WeightSpot) -> Result<(), String> {
        let (Some(body), Some(stroke)) = (&mut self.body, &self.stroke) else { return Ok(()) };
        body.painter.stroke(&body.rig, unit, &stroke.settings, from, to)?;
        for (id, faces) in body.painter.take_changes() {
            if let Some(view) = body.views.iter_mut().find(|v| v.id == id) {
                view.changes.extend(faces);
            }
        }
        Ok(())
    }
}

impl Editor {
    pub fn is_weighting(&self) -> bool {
        self.workspace == Workspace::Rig && self.rigging.mode == RigMode::Weights
    }

    /// Prepares the model for the weight brush, and follows changes of the project.
    pub(crate) fn sync_weights(&mut self, session: &Session) {
        let Some((root, rig)) = self.rig_target(session).filter(|_| self.is_weighting()) else {
            self.weighting.leave();
            return;
        };
        let (doc, revision) = (session.doc(), session.revision());
        if let Some(body) = self.weighting.body.as_mut().filter(|b| b.painter.root == root) {
            if body.revision == revision {
                return;
            }
            if body.painter.is_current(doc, &mut self.evaluator) {
                (body.revision, body.rig) = (revision, rig);
                return;
            }
        }
        // Undo or an AI tool changed something, so a stroke that is not finished is lost.
        self.weighting.leave();
        // Without visible parts there is nothing to paint, which the panel says.
        let Ok(painter) = RigPainter::new(doc, root, &mut self.evaluator) else { return };
        self.weighting.body = Some(Body { painter, rig, revision, views: Vec::new() });
        if self.weighting.sized_for != Some(root) {
            let size = self.evaluator.bounds(doc, &[root]).size().max_element();
            self.weighting.radius = (size * 8.0).round().max(1.0) / 100.0;
            self.weighting.sized_for = Some(root);
        }
    }

    /// Stores the finished stroke as one undo step.
    pub(crate) fn finish_weights(&mut self, session: &mut Session) -> Result<(), String> {
        self.weighting.stroke = None;
        let Some(body) = &mut self.weighting.body else { return Ok(()) };
        let parts = body.painter.finish();
        if parts.is_empty() {
            return Ok(());
        }
        session.set_gesture(false);
        session.edit(|doc| body.painter.store(doc, &parts))?;
        body.painter.keep(session.doc(), &mut self.evaluator);
        body.revision = session.revision();
        Ok(())
    }
}
