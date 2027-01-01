//! Copies of unsaved work for the case that the program or the computer stops.

mod copies;

pub use copies::Copy;

use crate::dialogs::Dialog;
use crate::editor::Editor;
use polyonga_ai::SharedSession;
use polyonga_core::{Document, Session, project};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const INTERVAL: Duration = Duration::from_secs(45);
/// Pause after a copy that could not be written.
const RETRY: Duration = Duration::from_secs(10);
/// While a copy is written, its result is looked for this often.
const POLL: Duration = Duration::from_millis(200);

/// Counts how often the work was saved or given up. Held while writing, so that a copy of
/// older work can never appear afterwards.
static DISCARDED: Mutex<u64> = Mutex::new(0);

fn discarded() -> MutexGuard<'static, u64> {
    DISCARDED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Recovery {
    interval: Duration,
    next: Instant,
    /// State of the project in the newest copy, if there is one.
    saved: Option<u64>,
    /// State that is being written.
    writing: Option<(u64, Receiver<Result<(), String>>)>,
    has_failed: bool,
}

impl Default for Recovery {
    fn default() -> Self {
        Self::every(INTERVAL)
    }
}

impl Recovery {
    pub fn every(interval: Duration) -> Self {
        Self { interval, next: Instant::now() + interval, saved: None, writing: None, has_failed: false }
    }

    pub fn claim() {
        copies::claim();
    }

    /// Copies unsaved work from time to time. Returns when it wants to be called again.
    pub fn tick(&mut self, ed: &mut Editor, shared: &SharedSession) -> Option<Duration> {
        if matches!(ed.dialog, Some(Dialog::Recover(_))) {
            return None;
        }
        if !self.finish_writing(ed) {
            return Some(POLL);
        }
        let (revision, dirty) = {
            let session = shared.lock();
            (session.revision(), session.is_dirty())
        };
        if !dirty {
            // Saved by an AI tool or undone completely, so there is nothing to recover.
            if self.saved.take().is_some() {
                ed.report(Self::discard());
            }
            return None;
        }
        if self.saved == Some(revision) {
            return None;
        }
        let rest = self.next.saturating_duration_since(Instant::now());
        if !rest.is_zero() {
            return Some(rest);
        }
        let (doc, source) = {
            let session = shared.lock();
            (session.doc().clone(), session.path.clone())
        };
        self.start_writing(revision, doc, source);
        Some(POLL)
    }

    /// Returns false while a copy is still being written.
    fn finish_writing(&mut self, ed: &mut Editor) -> bool {
        let Some((revision, result)) = &self.writing else { return true };
        let result = match result.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("could not write the recovery file".into()),
            Ok(result) => result,
        };
        match result {
            Ok(()) => {
                self.saved = Some(*revision);
                self.next = Instant::now() + self.interval;
                self.has_failed = false;
            }
            Err(e) => {
                self.next = Instant::now() + RETRY;
                // Told once, not again with every try.
                if !std::mem::replace(&mut self.has_failed, true) {
                    ed.report::<()>(Err(e));
                }
            }
        }
        self.writing = None;
        true
    }

    /// Writing a big project takes a while, so it does not hold up the window.
    fn start_writing(&mut self, revision: u64, doc: Document, source: Option<PathBuf>) {
        let (sender, receiver) = channel();
        self.writing = Some((revision, receiver));
        let count = *discarded();
        std::thread::spawn(move || {
            let current = discarded();
            let result = if *current == count { Self::write(&doc, source.as_deref()) } else { Ok(()) };
            // Nobody listens any more once the window is closed.
            let _ = sender.send(result);
        });
    }

    /// Writes a copy right now.
    pub fn write(doc: &Document, source: Option<&Path>) -> Result<(), String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        copies::write(doc, source, now.as_secs()).map_err(|e| format!("could not write the recovery file: {e}"))
    }

    /// Offers work that a previous run could not save.
    pub fn offer(ed: &mut Editor) -> Self {
        let (copies, problem) = copies::load();
        if copies.is_empty() {
            if let Some(problem) = problem {
                ed.report::<()>(Err(problem));
            }
            return Self::default();
        }
        ed.dialog = Some(Dialog::Recover(Box::new(Offer { copies, chosen: 0 })));
        // The copies belong to no known state, but they go away like any other.
        Self { saved: Some(u64::MAX), ..Self::default() }
    }

    /// Called when the work was saved or knowingly thrown away.
    pub fn discard() -> Result<(), String> {
        *discarded() += 1;
        copies::remove_all()
    }

    pub fn restore(ed: &mut Editor, session: &mut Session, copy: &Copy) {
        // The saved project comes first, so that undo leads back to it.
        let saved = copy.source.as_ref().and_then(|path| Some((project::load(path).ok()?, path.clone())));
        let (doc, path) = saved.map_or_else(Default::default, |(doc, path)| (doc, Some(path)));
        session.open(doc, path);
        // An edit instead of a fresh project, so it counts as unsaved.
        let result = session.edit(|d| {
            *d = copy.doc.clone();
            Ok(())
        });
        ed.report(result);
        ed.enter_project(session);
        ed.frame(session);
    }
}

/// Copies to choose from after a crash.
pub struct Offer {
    pub copies: Vec<Copy>,
    pub chosen: usize,
}
