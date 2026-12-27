//! A copy of unsaved work for the case that the program or the computer stops.

use crate::dialogs::Dialog;
use crate::editor::Editor;
use polyonga_ai::SharedSession;
use polyonga_core::paths::data_dir;
use polyonga_core::{Document, Session, log, project};
use std::fs::File;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_secs(45);
/// Open windows that can keep their own copy.
const MAX_WINDOWS: usize = 16;

/// Number of this window. The locked file tells other windows that it is taken, and Windows
/// releases it even after a crash.
static WINDOW: OnceLock<(usize, File)> = OnceLock::new();

pub struct Recovery {
    last: Instant,
    /// State of the project in the recovery file, if there is one.
    saved: Option<u64>,
}

impl Default for Recovery {
    fn default() -> Self {
        Self { last: Instant::now(), saved: None }
    }
}

fn file(window: usize) -> PathBuf {
    data_dir().join(if window == 0 { "recovery.polyonga".into() } else { format!("recovery-{window}.polyonga") })
}

fn own_file() -> PathBuf {
    file(WINDOW.get().map_or(0, |w| w.0))
}

fn lock(window: usize) -> Option<File> {
    let path = data_dir().join(format!("window-{window}.lock"));
    let file = File::options().create(true).write(true).truncate(false).open(path).ok()?;
    file.try_lock().is_ok().then_some(file)
}

impl Recovery {
    /// Reserves a recovery file for this window and takes over what a crashed one left.
    pub fn claim() {
        if let Err(e) = std::fs::create_dir_all(data_dir()) {
            log::write(format!("could not create the data folder: {e}"));
        }
        let Some((own, handle)) = (0..MAX_WINDOWS).find_map(|w| Some((w, lock(w)?))) else {
            log::write("no recovery file is free");
            return;
        };
        if !file(own).exists()
            && let Some(lost) = (own + 1..MAX_WINDOWS).find(|&w| file(w).exists() && lock(w).is_some())
            && let Err(e) = std::fs::rename(file(lost), file(own))
        {
            log::write(format!("could not take over a recovery file: {e}"));
        }
        // Only fails when it was claimed before, and then the first number stays.
        let _ = WINDOW.set((own, handle));
    }

    /// Copies unsaved work from time to time. Returns when it wants to be called again.
    pub fn tick(&mut self, ed: &mut Editor, shared: &SharedSession) -> Option<Duration> {
        if matches!(ed.dialog, Some(Dialog::Recover(_))) {
            return None;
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
        if let Some(rest) = INTERVAL.checked_sub(self.last.elapsed()).filter(|r| !r.is_zero()) {
            return Some(rest);
        }
        self.last = Instant::now();
        let doc = shared.lock().doc().clone();
        ed.report(project::save(&doc, &own_file()));
        self.saved = Some(revision);
        None
    }

    /// Offers work that a previous run could not save.
    pub fn offer(ed: &mut Editor) -> Self {
        let path = own_file();
        if !path.exists() {
            return Self::default();
        }
        match project::load(&path) {
            Ok(doc) => ed.dialog = Some(Dialog::Recover(Box::new(doc))),
            Err(e) => {
                ed.toasts.error(e);
                // Kept for people, but not offered at every start.
                if let Err(e) = std::fs::rename(&path, path.with_extension("broken")) {
                    log::write(format!("could not rename the recovery file: {e}"));
                }
            }
        }
        // The file belongs to no known state, but it goes away like any other.
        Self { saved: Some(u64::MAX), ..Self::default() }
    }

    /// Called when the work was saved or knowingly thrown away.
    pub fn discard() -> Result<(), String> {
        match std::fs::remove_file(own_file()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("could not remove the recovery file: {e}"))
            }
            _ => Ok(()),
        }
    }

    pub fn restore(ed: &mut Editor, session: &mut Session, doc: Document) {
        session.open(Document::default(), None);
        // An edit instead of a fresh project, so it counts as unsaved.
        let result = session.edit(|d| {
            *d = doc;
            Ok(())
        });
        ed.report(result);
        ed.reset_modes();
        ed.frame(session);
    }
}
