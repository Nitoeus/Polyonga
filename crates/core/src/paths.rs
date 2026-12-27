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
    let fail = |e: std::io::Error| format!("could not write {}: {e}", path.display());
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, bytes).map_err(fail)?;
    std::fs::rename(&temp, path).map_err(|e| {
        // The rename error is the one worth reporting; the leftover file is harmless.
        let _ = std::fs::remove_file(&temp);
        fail(e)
    })
}
