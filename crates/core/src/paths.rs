use std::path::{Path, PathBuf};

/// Folder for settings, user parts and the live connection file.
/// `POLYONGA_DATA_DIR` overrides it, which tests and portable installs use.
pub fn data_dir() -> PathBuf {
    let from = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    from("POLYONGA_DATA_DIR")
        .or_else(|| from("APPDATA").map(|p| p.join("polyonga")))
        .or_else(|| from("XDG_CONFIG_HOME").map(|p| p.join("polyonga")))
        .or_else(|| from("HOME").map(|p| p.join(".config/polyonga")))
        .unwrap_or_else(|| PathBuf::from("polyonga-data"))
}

/// Writes through a temporary file, so a crash never leaves half a file behind.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_together(&[(path, bytes)])
}

/// Writes files that belong together. They take their places at the end, one right after the
/// other, so that nothing changes when there is no space left or the first one is in use.
pub fn write_together(files: &[(&Path, &[u8])]) -> Result<(), String> {
    let mut temps = Vec::with_capacity(files.len());
    let result = place(files, &mut temps);
    if result.is_err() {
        // The first error is the one worth reporting; leftover files are harmless.
        temps.iter().for_each(|temp| drop(std::fs::remove_file(temp)));
    }
    result
}

fn place(files: &[(&Path, &[u8])], temps: &mut Vec<PathBuf>) -> Result<(), String> {
    let fail = |path: &Path, e: std::io::Error| format!("could not write {}: {e}", path.display());
    for (path, bytes) in files {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| fail(path, e))?;
        }
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        temps.push(temp.into());
        std::fs::write(&temps[temps.len() - 1], bytes).map_err(|e| fail(path, e))?;
    }
    files.iter().zip(temps).try_for_each(|((path, _), temp)| std::fs::rename(temp, path).map_err(|e| fail(path, e)))
}
