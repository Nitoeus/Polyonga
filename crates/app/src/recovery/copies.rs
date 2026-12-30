//! Files with copies of unsaved work: `recovery-<window>-<unix time>.polyonga`.

use polyonga_core::paths::data_dir;
use polyonga_core::{Document, log, project};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

/// Open windows that can keep their own copies.
const MAX_WINDOWS: usize = 16;
const MINUTE: u64 = 60;

/// Number of this window. The locked file tells other windows that it is taken, and Windows
/// releases it even after a crash.
static WINDOW: OnceLock<(usize, File)> = OnceLock::new();

/// One saved state of unsaved work.
pub struct Copy {
    /// Unix time.
    pub time: u64,
    pub doc: Document,
    /// File that the project was opened from.
    pub source: Option<PathBuf>,
}

fn lock(window: usize) -> Option<File> {
    let path = data_dir().join(format!("window-{window}.lock"));
    let file = File::options().create(true).write(true).truncate(false).open(path).ok()?;
    file.try_lock().is_ok().then_some(file)
}

fn window() -> usize {
    WINDOW.get().map_or(0, |w| w.0)
}

fn path(window: usize, time: u64) -> PathBuf {
    data_dir().join(format!("recovery-{window}-{time}.polyonga"))
}

/// Window and time in the name of a copy. Version 1 kept one file without a time.
fn parse(path: &Path) -> Option<(usize, u64)> {
    if path.extension()? != "polyonga" {
        return None;
    }
    let rest = path.file_stem()?.to_str()?.strip_prefix("recovery")?;
    let numbers: Vec<u64> = rest.split('-').skip(1).map(str::parse).collect::<Result<_, _>>().ok()?;
    let written = || {
        let modified = path.metadata().and_then(|m| m.modified()).ok();
        modified.and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
    };
    match numbers[..] {
        [] if rest.is_empty() => Some((0, written())),
        [window] => Some((window as usize, written())),
        [window, time] => Some((window as usize, time)),
        _ => None,
    }
}

/// Copies of a window, newest first.
fn list(window: usize) -> Vec<(u64, PathBuf)> {
    let entries = match std::fs::read_dir(data_dir()) {
        Ok(entries) => entries,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::write(format!("could not look for recovery files: {e}"));
            }
            return Vec::new();
        }
    };
    let paths = entries.flatten().map(|e| e.path());
    let mut found: Vec<_> =
        paths.filter_map(|p| parse(&p).filter(|(w, _)| *w == window).map(|(_, time)| (time, p))).collect();
    found.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    found
}

/// Reserves a number for this window and takes over what a crashed one left.
pub fn claim() {
    if let Err(e) = std::fs::create_dir_all(data_dir()) {
        log::write(format!("could not create the data folder: {e}"));
    }
    let Some((own, handle)) = (0..MAX_WINDOWS).find_map(|w| Some((w, lock(w)?))) else {
        log::write("no recovery file is free");
        return;
    };
    if list(own).is_empty()
        && let Some(lost) = (own + 1..MAX_WINDOWS).find(|&w| !list(w).is_empty() && lock(w).is_some())
    {
        for (time, old) in list(lost) {
            if let Err(e) = std::fs::rename(old, path(own, time)) {
                log::write(format!("could not take over a recovery file: {e}"));
            }
        }
    }
    // Only fails when it was claimed before, and then the first number stays.
    let _ = WINDOW.set((own, handle));
}

/// Readable copies of this window, newest first, and the problem of the first broken one.
pub fn load() -> (Vec<Copy>, Option<String>) {
    let mut problem = None;
    let mut copies = Vec::new();
    for (time, path) in list(window()) {
        match project::load_copy(&path) {
            Ok((doc, source)) => copies.push(Copy { time, doc, source }),
            Err(e) => {
                log::write(&e);
                problem.get_or_insert(e);
                // Kept for people, but not offered at every start.
                if let Err(e) = std::fs::rename(&path, path.with_extension("broken")) {
                    log::write(format!("could not rename the recovery file: {e}"));
                }
            }
        }
    }
    (copies, problem)
}

pub fn write(doc: &Document, source: Option<&Path>, now: u64) -> Result<(), String> {
    project::save_copy(doc, source, &path(window(), now))?;
    let copies = list(window());
    let ages: Vec<u64> = copies.iter().map(|(time, _)| now.saturating_sub(*time)).collect();
    for i in surplus(&ages) {
        if let Err(e) = std::fs::remove_file(&copies[i].1) {
            log::write(format!("could not remove an old recovery file: {e}"));
        }
    }
    Ok(())
}

pub fn remove_all() -> Result<(), String> {
    let mut result = Ok(());
    for (_, path) in list(window()) {
        if let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            result = Err(format!("could not remove the recovery file: {e}"));
        }
    }
    result
}

/// Copies that are not needed, from their ages in seconds, newest first. What stays is the
/// newest one, one about 5 and one about 15 minutes old, and what grows into them. Two slots
/// in the middle, because the next copy has to be there before the last one leaves.
fn surplus(ages: &[u64]) -> Vec<usize> {
    let oldest = |from: u64, to: u64| ages.iter().rposition(|a| (from..to).contains(a));
    let past = ages.iter().position(|&a| a >= 15 * MINUTE);
    let keep = [
        ages.first().map(|_| 0),
        oldest(0, 5 * MINUTE),
        oldest(5 * MINUTE, 10 * MINUTE),
        oldest(10 * MINUTE, 15 * MINUTE),
        past,
    ];
    (0..ages.len()).filter(|i| !keep.contains(&Some(*i))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read() {
        assert_eq!(parse(Path::new("recovery-2-1700.polyonga")), Some((2, 1700)));
        assert_eq!(parse(Path::new("recovery.polyonga")), Some((0, 0)));
        assert_eq!(parse(Path::new("recovery-3.polyonga")), Some((3, 0)));
        for other in ["recovery-2-1700.broken", "recovery-x.polyonga", "recovery-1-2-3.polyonga", "house.polyonga"] {
            assert_eq!(parse(Path::new(other)), None, "{other}");
        }
    }

    #[test]
    fn older_copies_stay_available() {
        let mut times: Vec<u64> = Vec::new();
        for step in 0..200 {
            let now = 10_000 + step * 45;
            times.insert(0, now);
            let ages: Vec<u64> = times.iter().map(|t| now - t).collect();
            let gone = surplus(&ages);
            times = times.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(_, t)| *t).collect();
            assert!(times.len() <= 5 && times[0] == now);
            let has = |from: u64, to: u64| times.iter().any(|t| (from..=to).contains(&(now - t)));
            assert!(step * 45 < 6 * MINUTE || has(5 * MINUTE, 15 * MINUTE), "step {step}: {times:?}");
            assert!(step * 45 < 30 * MINUTE || has(15 * MINUTE, 30 * MINUTE), "step {step}: {times:?}");
        }
    }
}
