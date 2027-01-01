//! The tool that spreads linked copies over a surface.

use crate::editor::{Editor, Tool};
use crate::i18n::I18n;
use crate::workspace::Workspace;
use glam::Vec3;
use polyonga_core::{Document, Ground, Instance, ObjectId, Scatter, Session};
use polyonga_render::pick::Hit;
use std::collections::HashSet;

/// Copies that can still be changed.
pub(crate) struct Made {
    /// The project without them.
    pub before: Document,
    pub revision: u64,
    pub group: ObjectId,
}

impl Made {
    /// Makes copies instead of earlier ones. All of it is one step to undo. `None` when that
    /// changed nothing, because then there is no step of its own.
    pub fn again(
        earlier: Option<&Self>,
        session: &mut Session,
        make: impl FnOnce(&mut Document) -> Result<ObjectId, String>,
    ) -> Result<Option<Self>, String> {
        if earlier.is_none() {
            // Taking them back must not undo anything else that the same click ended.
            session.set_gesture(false);
        }
        let revision = session.revision();
        let before = earlier.map_or(session.doc(), |made| &made.before).clone();
        let group = if earlier.is_some() { session.remake(&before, make) } else { session.edit(make) }?;
        let has_step = earlier.is_some() || session.revision() != revision;
        Ok(has_step.then(|| Self { before, revision: session.revision(), group }))
    }

    /// Removes the copies, unless something else was changed since.
    pub fn take_back(self, session: &mut Session) {
        if self.revision == session.revision() {
            session.undo();
        }
    }
}

pub struct ScatterTool {
    /// What is copied.
    pub sources: Vec<ObjectId>,
    pub how: Scatter,
    /// Side of a shape that is pointed at, or that has the copies.
    side: Option<(ObjectId, Vec3)>,
    ground: Option<Ground>,
    /// Where copies would stand.
    pub places: Vec<Vec3>,
    /// What the places were made for.
    known: Option<(u64, Scatter)>,
    made: Option<Made>,
}

impl ScatterTool {
    fn new(sources: Vec<ObjectId>) -> Self {
        Self { sources, how: Scatter::default(), side: None, ground: None, places: vec![], known: None, made: None }
    }

    pub fn has_copies(&self) -> bool {
        self.made.is_some()
    }

    /// Objects that cannot be covered: what is scattered, and the copies.
    pub fn is_own(&self, doc: &Document) -> HashSet<ObjectId> {
        let own: Vec<_> = self.sources.iter().copied().chain(self.made.as_ref().map(|m| m.group)).collect();
        doc.subtrees(&own)
    }

    /// Shows where copies would stand on the side under the pointer. `scene` is the number
    /// of the current scene.
    pub fn aim(&mut self, hit: Option<Hit>, scene: u64, instances: &[Instance]) {
        let side = hit.map(|h| (h.id, Ground::side(h.normal)));
        if (side, Some((scene, self.how))) == (self.side, self.known) {
            return;
        }
        (self.side, self.known) = (side, Some((scene, self.how)));
        let instance = side.and_then(|(id, _)| instances.iter().find(|i| i.id == id));
        self.ground = instance.zip(side).map(|(instance, (_, toward))| Ground::new(instance, toward));
        let places = self.ground.as_ref().map(|ground| ground.places(&self.how));
        self.places = places.unwrap_or_default().into_iter().map(|p| p.0).collect();
    }

    /// Makes the copies on the side that was pointed at, instead of any earlier ones.
    pub fn make(&mut self, ed: &mut Editor, session: &mut Session, i18n: I18n) -> Result<(), String> {
        let Some(ground) = &self.ground else { return Err("point at a surface first".into()) };
        let before = self.made.as_ref().map_or(session.doc(), |made| &made.before);
        let seeds = ed.evaluator.seeds(before, &self.sources);
        let first = self.sources.first().and_then(|&id| before.get(id)).map_or("", |o| o.name.as_str());
        let name = format!("{}: {first}", i18n.t("scatter.group"));
        let make = |doc: &mut Document| doc.scatter(&seeds, ground, &self.how, &name);
        self.made = Made::again(self.made.as_ref(), session, make)?;
        self.places.clear();
        Ok(())
    }

    /// Whether the copies are still the last thing that was changed.
    fn is_current(&self, session: &Session) -> bool {
        self.made.as_ref().is_none_or(|made| made.revision == session.revision())
            && self.sources.iter().all(|&id| session.doc().get(id).is_some())
    }
}

/// Takes the tool, or puts it away. Copies that were made stay.
pub fn toggle(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    if ed.scatter.is_some() {
        finish(ed, session);
        return Ok(());
    }
    let sources = session.doc().top_level(&session.selection);
    if sources.is_empty() {
        return Err("select something first".into());
    }
    ed.enter(Workspace::Model);
    if !matches!(ed.tool, Tool::Select | Tool::Move | Tool::Rotate | Tool::Scale) {
        ed.set_tool(Tool::Move);
    }
    (ed.mesh_edit, ed.sculpt, ed.painting, ed.placing) = (None, None, None, None);
    (ed.hole, ed.along) = (None, None);
    ed.measured.clear();
    ed.scatter = Some(ScatterTool::new(sources));
    Ok(())
}

/// Ends the tool and keeps the copies, which are selected then.
pub fn finish(ed: &mut Editor, session: &mut Session) {
    if let Some(made) = ed.scatter.take().and_then(|tool| tool.made) {
        session.selection = vec![made.group];
    }
}

/// Ends the tool and takes the copies back.
pub fn cancel(ed: &mut Editor, session: &mut Session) {
    if let Some(made) = ed.scatter.take().and_then(|tool| tool.made) {
        made.take_back(session);
    }
}

impl Editor {
    /// Anything else that begins puts the tool away.
    pub(crate) fn sync_scatter(&mut self, session: &Session) {
        let is_editing = self.mesh_edit.is_some() || self.sculpt.is_some() || self.painting.is_some();
        let is_other = self.placing.is_some() || self.hole.is_some() || self.draw2d.is_some();
        let is_gone = self.scatter.as_ref().is_some_and(|tool| !tool.is_current(session));
        if is_editing || is_other || is_gone || self.workspace != Workspace::Model {
            self.scatter = None;
        }
    }
}
