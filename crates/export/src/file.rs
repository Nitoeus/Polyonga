//! The files of an export, which belong together.

use polyonga_core::paths::write_together;
use std::path::{Path, PathBuf};

/// A file that is ready to be written.
pub struct File {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub is_picture: bool,
}

/// Writes all files, the model first. When that one cannot be replaced, all stay as they are.
pub fn save(files: &[File]) -> Result<(), String> {
    write_together(&files.iter().map(|f| (&*f.path, &*f.bytes)).collect::<Vec<_>>())
}

/// A file that would be lost, although only the first one was asked about. Files for far away
/// belong to a model that is replaced, and so do the pictures that it holds.
pub fn in_the_way(files: &[File]) -> Option<&Path> {
    let (model, others) = files.split_first()?;
    let old = std::fs::read(&model.path).ok();
    let is_other = |file: &&File| {
        let Ok(there) = std::fs::read(&file.path) else { return file.path.exists() };
        let belongs = |old: &Vec<u8>| !file.is_picture || holds(old, &there);
        there != file.bytes && !old.as_ref().is_some_and(belongs)
    };
    others.iter().find(is_other).map(|file| &*file.path)
}

fn holds(all: &[u8], part: &[u8]) -> bool {
    part.is_empty() || all.windows(part.len()).any(|w| w == part)
}
