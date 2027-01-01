//! The tool that opens doors and windows: what it cuts and where the pointer puts it.

use crate::editor::{Editor, Tool};
use crate::i18n::I18n;
use crate::workspace::Workspace;
use glam::Vec3;
use polyonga_core::{Hole, HoleKind, Instance, ObjectId, Session, Spot, Surface};
use polyonga_render::pick::Hit;

pub struct HoleTool {
    /// Its size only counts after a person chose one; until then walls get what suits them.
    hole: Hole,
    is_sized: bool,
    /// Shape, face and place under the pointer, which stay while numbers are typed.
    pointed: Option<(ObjectId, usize, Vec3)>,
    /// Distances to the edges of the wall are multiples of this.
    step: Option<f32>,
    surface: Option<Surface>,
    pub spot: Option<Spot>,
}

impl HoleTool {
    pub fn new(kind: HoleKind) -> Self {
        Self { hole: Hole::new(kind), is_sized: false, pointed: None, step: None, surface: None, spot: None }
    }

    pub fn set_kind(&mut self, kind: HoleKind) {
        if kind != self.hole.kind {
            // How deep it goes has nothing to do with the kind.
            self.hole = Hole { depth: self.hole.depth, ..Hole::new(kind) };
            self.is_sized = false;
        }
    }

    /// The hole as it would be cut at the pointer.
    pub fn hole(&self) -> Hole {
        match &self.spot {
            Some(spot) if !self.is_sized => Hole { lift: self.hole.lift, ..spot.hole },
            _ => self.hole,
        }
    }

    /// Takes numbers that a person typed.
    pub fn change(&mut self, hole: Hole) {
        self.is_sized |= hole.size() != self.hole().size();
        self.hole = if self.is_sized { hole } else { Hole { lift: hole.lift, depth: hole.depth, ..self.hole } };
    }

    /// Whether the shape under the pointer has open edges, where holes may look broken.
    pub fn is_open(&self) -> bool {
        self.spot.is_some() && self.surface.as_ref().is_some_and(|s| s.is_open)
    }

    pub fn aim(&mut self, hit: Option<Hit>, step: Option<f32>) {
        self.step = step;
        self.pointed = hit.map(|h| (h.id, h.face, h.point));
    }

    /// Finds the place again, because the pointer, the numbers or the model may have changed.
    pub fn refresh(&mut self, scene: &[Instance]) {
        self.spot = None;
        let Some((id, face, point)) = self.pointed else { return };
        let Some(instance) = scene.iter().find(|i| i.id == id && !i.is_operand) else { return };
        let surface = match self.surface.take().filter(|s| s.is_of(instance)) {
            Some(surface) => surface,
            None => Surface::new(instance),
        };
        // The faces have other numbers after a change.
        if face < instance.mesh.mesh.faces.len() {
            self.spot = Some(surface.spot(&self.hole, face, point, self.step, !self.is_sized));
        }
        self.surface = Some(surface);
    }

    /// Cuts the hole and selects it, so that it can be moved and changed.
    pub fn commit(&mut self, session: &mut Session, i18n: I18n) -> Result<ObjectId, String> {
        let spot = self.spot.take().ok_or("point at a wall or another side first")?;
        let id = session.edit(|doc| doc.cut_hole(&spot, i18n.sub("hole", spot.hole.kind.id())))?;
        session.selection = vec![id];
        self.pointed = None;
        Ok(id)
    }
}

/// Takes the tool, or puts it away.
pub fn toggle(ed: &mut Editor, session: &Session) -> Result<(), String> {
    if ed.hole.take().is_some() {
        return Ok(());
    }
    if session.doc().is_empty() {
        return Err("add a wall or another shape first".into());
    }
    ed.enter(Workspace::Model);
    if !matches!(ed.tool, Tool::Select | Tool::Move | Tool::Rotate | Tool::Scale) {
        ed.set_tool(Tool::Move);
    }
    (ed.mesh_edit, ed.sculpt, ed.painting, ed.placing) = (None, None, None, None);
    (ed.scatter, ed.along) = (None, None);
    ed.measured.clear();
    ed.hole = Some(HoleTool::new(HoleKind::Door));
    Ok(())
}

impl Editor {
    /// Whether the next click puts something new into the scene.
    pub fn is_placing(&self) -> bool {
        self.placing.is_some() || self.hole.is_some() || self.scatter.is_some() || self.along.is_some()
    }

    /// Anything else that begins puts the tool away.
    pub(crate) fn sync_hole(&mut self) {
        let is_editing = self.mesh_edit.is_some() || self.sculpt.is_some() || self.painting.is_some();
        if is_editing || self.placing.is_some() || self.draw2d.is_some() || self.tool == Tool::Canvas {
            self.hole = None;
        }
    }

    /// Tells when the shape could not be cut.
    pub(crate) fn tell_failed_hole(&mut self, session: &Session, hole: ObjectId) {
        let Some(target) = session.doc().get(hole).and_then(|o| o.parent) else { return };
        if let Some(error) = self.evaluator.object(session.doc(), target).error.clone() {
            self.report::<()>(Err(error));
        }
    }
}
