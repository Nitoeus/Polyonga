//! Baking objects into one with a single picture, while the window stays usable.

use crate::editor::Editor;
use polyonga_core::geometry::bake::Progress;
use polyonga_core::{BakeJob, BakedObject, ObjectId, Session};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The open settings, and the work once it began.
#[derive(Default)]
pub struct Baking {
    run: Option<Run>,
    /// Square meters of the selected surface, for a state of the project.
    area: Option<(u64, Vec<ObjectId>, f32)>,
}

struct Run {
    result: Receiver<Option<BakedObject>>,
    progress: Arc<Progress>,
    revision: u64,
    name: String,
}

impl Drop for Run {
    fn drop(&mut self) {
        // Nobody waits for the result any more.
        self.progress.stop();
    }
}

impl Baking {
    /// From 0 to 1 while it works.
    pub fn progress(&self) -> Option<f32> {
        self.run.as_ref().map(|run| run.progress.part())
    }
}

impl Editor {
    /// Surface of the selection in square meters.
    pub(crate) fn bake_area(&mut self, session: &Session) -> f32 {
        let key = (session.revision(), session.selection.clone());
        if let Some((revision, ids, area)) = self.baking.as_ref().and_then(|b| b.area.as_ref())
            && (*revision, ids) == (key.0, &key.1)
        {
            return *area;
        }
        let job = BakeJob::new(session.doc(), &key.1, Default::default(), &mut self.evaluator);
        // Without a visible shape there is nothing to measure, which starting then reports.
        let area = job.map_or(0.0, |job| job.area());
        if let Some(baking) = &mut self.baking {
            baking.area = Some((key.0, key.1, area));
        }
        area
    }

    /// Begins to work on another thread. `repaint` is called when it is done.
    pub(crate) fn start_baking(
        &mut self,
        session: &Session,
        repaint: impl FnOnce() + Send + 'static,
    ) -> Result<(), String> {
        let doc = session.doc();
        let job = BakeJob::new(doc, &session.selection, self.uv.bake, &mut self.evaluator)?;
        let name = match doc.top_level(&session.selection)[..] {
            [id] => doc.require(id)?.name.clone(),
            _ => self.i18n().t("bake.name").to_owned(),
        };
        let progress = Arc::new(Progress::default());
        let (sender, result) = channel();
        let shared = progress.clone();
        std::thread::Builder::new()
            .name("bake".into())
            .spawn(move || {
                // The other side is gone when it was stopped.
                let _ = sender.send(job.run(&shared));
                repaint();
            })
            .map_err(|e| e.to_string())?;
        let run = Run { result, progress, revision: session.revision(), name };
        self.baking.get_or_insert_default().run = Some(run);
        Ok(())
    }

    /// Puts a finished object into the project.
    pub(crate) fn receive_baked(&mut self, session: &mut Session) {
        let Some(run) = self.baking.as_mut().and_then(|b| b.run.as_mut()) else { return };
        let result = match run.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Some(baked)) if run.revision == session.revision() => Ok((baked, std::mem::take(&mut run.name))),
            Ok(Some(_)) => Err("the project changed while baking; start again".to_owned()),
            Ok(None) | Err(TryRecvError::Disconnected) => Err("baking stopped unexpectedly".to_owned()),
        };
        if let Some(baking) = &mut self.baking {
            baking.run = None;
        }
        let result = result.and_then(|(baked, name)| {
            let density = baked.density;
            session.set_gesture(false);
            Ok((session.edit(|doc| doc.add_baked(&name, baked))?, density))
        });
        if let Some((id, density)) = self.report(result) {
            session.selection = vec![id];
            self.baking = None;
            let i18n = self.i18n();
            let text =
                format!("{} {} {}", i18n.t("bake.done"), i18n.number(density.round() as usize), i18n.t("bake.density"));
            self.toasts.info(&text);
        }
    }
}
