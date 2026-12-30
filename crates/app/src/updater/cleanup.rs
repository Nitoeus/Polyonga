//! Removes what the last update left behind. The installer still runs for a moment when it
//! starts the new version, so its files are locked at first.

use polyonga_core::log;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// Pauses between the tries, together about ten minutes.
const PAUSES: [u64; 9] = [2, 3, 5, 10, 20, 40, 80, 160, 300];

/// True once a new download uses the folder. Held while removing.
static IN_USE: Mutex<bool> = Mutex::new(false);

pub fn folder() -> PathBuf {
    std::env::temp_dir().join("polyonga-update")
}

/// Keeps the folder for a new download.
pub fn reserve_folder() {
    *IN_USE.lock().unwrap_or_else(PoisonError::into_inner) = true;
}

/// Removes old files in the background, so nobody has to wait for it.
pub fn clean_up() {
    std::thread::spawn(|| {
        let pauses = PAUSES.map(Duration::from_secs);
        // The installer renames a running program to `polyonga.1.old`.
        let mut paths = old_programs();
        paths.push(folder());
        for (path, e) in remove_later(paths, &pauses) {
            // Locked files are normal and the next start tries again.
            if !is_locked(&e) {
                log::write(format!("could not remove {}: {e}", path.display()));
            }
        }
    });
}

fn old_programs() -> Vec<PathBuf> {
    let folder = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned()));
    let files = folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten();
    files
        .filter(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            name.starts_with("polyonga.") && name.ends_with(".old")
        })
        .map(|file| file.path())
        .collect()
}

/// Tries to remove files and folders again after each pause. Returns what is left.
pub fn remove_later(paths: Vec<PathBuf>, pauses: &[Duration]) -> Vec<(PathBuf, Error)> {
    let mut left = try_all(paths);
    for pause in pauses {
        // Waiting only helps while another program uses the files.
        if !left.iter().any(|(_, e)| is_locked(e)) {
            break;
        }
        std::thread::sleep(*pause);
        left = try_all(left.into_iter().map(|(path, _)| path).collect());
    }
    left
}

fn try_all(paths: Vec<PathBuf>) -> Vec<(PathBuf, Error)> {
    let in_use = IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
    let paths = paths.into_iter().filter(|path| !(*in_use && *path == folder()));
    paths.filter_map(|path| remove(&path).err().map(|e| (path, e))).collect()
}

fn remove(path: &Path) -> Result<(), Error> {
    let result = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    result.or_else(|e| if e.kind() == ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

fn is_locked(e: &Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    // A program that runs cannot be removed, which Windows reports as missing permission.
    matches!(e.raw_os_error(), Some(SHARING_VIOLATION | LOCK_VIOLATION))
        || matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::DirectoryNotEmpty)
}
