//! Fonts by name or file.

use skrifa::Font;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

/// Strong fonts that come with Windows, whose letters are wide enough for low poly models.
const FONTS: [(&str, &str); 10] = [
    ("Arial", "arialbd.ttf"),
    ("Segoe UI", "segoeuib.ttf"),
    ("Verdana", "verdanab.ttf"),
    ("Trebuchet", "trebucbd.ttf"),
    ("Impact", "impact.ttf"),
    ("Arial Black", "ariblk.ttf"),
    ("Georgia", "georgiab.ttf"),
    ("Times New Roman", "timesbd.ttf"),
    ("Comic Sans", "comicbd.ttf"),
    ("Consolas", "consolab.ttf"),
];

/// Larger files are no fonts for a few words.
const MOST_BYTES: u64 = 64 * 1024 * 1024;

fn folder() -> PathBuf {
    std::env::var_os("WINDIR").map_or_else(|| PathBuf::from("C:/Windows"), PathBuf::from).join("Fonts")
}

/// Names of the fonts that can be used without a file. The first one is the usual one.
pub fn installed() -> &'static [&'static str] {
    static FOUND: LazyLock<Vec<&str>> = LazyLock::new(|| {
        let folder = folder();
        FONTS.iter().filter(|(_, file)| folder.join(file).is_file()).map(|(name, _)| *name).collect()
    });
    &FOUND
}

/// Font with a name or in a file; the usual one without either.
pub fn find(font: &str) -> Result<Font, String> {
    static KNOWN: LazyLock<Mutex<HashMap<PathBuf, Font>>> = LazyLock::new(Mutex::default);
    let name = if font.is_empty() { *installed().first().ok_or("choose a font file")? } else { font };
    // Projects from others could name a computer that waits for calls.
    if name.starts_with(['\\', '/']) {
        return Err("a font file has to be on this computer".into());
    }
    let path = match FONTS.iter().find(|(known, _)| known.eq_ignore_ascii_case(name)) {
        Some((_, file)) => folder().join(file),
        None if Path::new(name).is_absolute() => name.into(),
        None => return Err(format!("this font is not known; use one of these or a file: {}", installed().join(", "))),
    };
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(font) = known.get(&path) {
        return Ok(font.clone());
    }
    let unreadable = |e: std::io::Error| format!("the font could not be read: {name}: {e}");
    if std::fs::metadata(&path).map_err(unreadable)?.len() > MOST_BYTES {
        return Err("this font file is too large".into());
    }
    let bytes = std::fs::read(&path).map_err(unreadable)?;
    let font = Font::new(bytes, 0).ok_or("this file is not a font")?;
    known.insert(path, font.clone());
    Ok(font)
}
