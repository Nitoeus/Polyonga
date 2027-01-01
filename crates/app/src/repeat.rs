//! Repeats the last copy: another one, moved, turned and scaled as much as the one before.

use crate::actions::selected;
use crate::editor::Editor;
use glam::Mat4;
use polyonga_core::{Document, ObjectId, Session};

/// Older copies than this are not needed to go on after undoing.
const MOST_STEPS: usize = 200;

struct Copied {
    id: ObjectId,
    source: ObjectId,
    /// Where the copy would be without the step from its source.
    from: Mat4,
    /// Last known places of the source and the copy.
    seen: [Mat4; 2],
}

impl Copied {
    fn new(doc: &Document, id: ObjectId, source: ObjectId) -> Self {
        let seen = [source, id].map(|id| doc.world_matrix(id));
        Self { id, source, from: seen[0], seen }
    }

    /// Moving the source and the copy together does not change the step between them.
    fn follow(&mut self, doc: &Document) {
        let now = [self.source, self.id].map(|id| doc.world_matrix(id));
        if now[0] != self.seen[0] && now[1] != self.seen[1] {
            let [source, copy] = std::array::from_fn(|i| now[i] * self.seen[i].inverse());
            if source.abs_diff_eq(copy, 1e-3) {
                self.from = source * self.from;
            }
        }
        self.seen = now;
    }
}

struct Step {
    copies: Vec<Copied>,
    is_linked: bool,
}

/// Copies that were made one after the other, each from the one before.
#[derive(Default)]
pub struct Repeat {
    steps: Vec<Step>,
    /// Project revision that the places belong to.
    revision: u64,
}

impl Repeat {
    fn note(&mut self, sources: &[ObjectId], session: &Session, is_linked: bool) {
        if self.steps.len() == MOST_STEPS {
            self.steps.remove(0);
        }
        let pairs = session.selection.iter().zip(sources);
        let copies = pairs.map(|(&id, &source)| Copied::new(session.doc(), id, source)).collect();
        self.steps.push(Step { copies, is_linked });
        self.revision = session.revision();
    }

    /// Forgets copies that were deleted or undone, because their numbers can be used again.
    pub(crate) fn sync(&mut self, session: &Session) {
        if self.revision == session.revision() {
            return;
        }
        self.revision = session.revision();
        let doc = session.doc();
        for step in &mut self.steps {
            step.copies.retain(|copy| doc.get(copy.id).is_some());
            step.copies.iter_mut().for_each(|copy| copy.follow(doc));
        }
        self.steps.retain(|step| !step.copies.is_empty());
    }

    /// Forgets everything when one of these objects belongs to it.
    pub(crate) fn forget(&mut self, ids: &[ObjectId]) {
        if self.steps.iter().flat_map(|step| &step.copies).any(|copy| ids.contains(&copy.id)) {
            self.steps.clear();
        }
    }

    /// What happened to the last copies since they were made; `None` while they still are where
    /// their sources were.
    fn changes(&self, doc: &Document) -> Option<Vec<(ObjectId, Mat4)>> {
        let copies = &self.steps.last()?.copies;
        // One of them may have been put below another one.
        let top = doc.top_level(&copies.iter().map(|copy| copy.id).collect::<Vec<_>>());
        let copies = copies.iter().filter(|copy| top.contains(&copy.id));
        let changes: Vec<_> = copies.map(|c| (c.id, doc.world_matrix(c.id) * c.from.inverse())).collect();
        changes.iter().any(|(_, change)| !change.abs_diff_eq(Mat4::IDENTITY, 1e-5)).then_some(changes)
    }

    pub fn is_ready(&self, doc: &Document) -> bool {
        self.changes(doc).is_some()
    }

    /// Whether the selection is what would be repeated.
    pub fn is_offered(&self, session: &Session) -> bool {
        let is_last = |step: &Step| step.copies.iter().map(|c| c.id).eq(session.selection.iter().copied());
        self.steps.last().is_some_and(is_last) && self.is_ready(session.doc())
    }
}

fn copy(doc: &mut Document, ids: &[ObjectId], is_linked: bool) -> Result<Vec<ObjectId>, String> {
    if is_linked { doc.duplicate_linked(ids) } else { doc.duplicate(ids) }
}

/// Copies the selection. The copies sit exactly on the originals, so moving is the next step.
pub fn duplicate(ed: &mut Editor, session: &mut Session, is_linked: bool) -> Result<(), String> {
    let ids = selected(session)?;
    session.selection = session.edit(|doc| copy(doc, &ids, is_linked))?;
    // Something else is repeated from now on.
    ed.repeat.steps.clear();
    ed.repeat.note(&ids, session, is_linked);
    ed.prepare_to_move();
    Ok(())
}

/// Copies the last copies and moves the new ones on by the same amount.
pub fn again(ed: &mut Editor, session: &mut Session) -> Result<(), String> {
    ed.repeat.sync(session);
    let step = ed.repeat.changes(session.doc()).zip(ed.repeat.steps.last().map(|step| step.is_linked));
    let (changes, is_linked) = step.ok_or("duplicate something and move the copy first")?;
    let ids: Vec<ObjectId> = changes.iter().map(|c| c.0).collect();
    session.selection = session.edit(|doc| {
        let copies = copy(doc, &ids, is_linked)?;
        for (&copy, (source, change)) in copies.iter().zip(&changes) {
            doc.set_world_matrix(copy, *change * doc.world_matrix(*source))?;
        }
        Ok(copies)
    })?;
    ed.repeat.note(&ids, session, is_linked);
    ed.prepare_to_move();
    Ok(())
}
