use crate::container;
use crate::document::Document;
use crate::migrate::{LINKED, MOVING, NEWEST, PAINTED, POSED, RIGGED, VERSION, upgrade};
use crate::object::Object;
use crate::paths::write_atomic;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use polyonga_geometry::Shape;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "polyonga";
const FORMAT: &str = "polyonga";
/// Name of the program before it became Polyonga; its projects still open.
pub const OLD_EXTENSION: &str = "polykit";

#[derive(Serialize)]
struct ProjectOut<'a> {
    format: &'a str,
    version: u32,
    /// File of the project, only in recovery copies.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a Path>,
    document: &'a Document,
    /// Pictures of the document as PNG files in Base64, only on the clipboard.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    images: Vec<String>,
}

#[derive(Deserialize)]
struct ProjectIn {
    format: String,
    version: u32,
    #[serde(default)]
    source: Option<PathBuf>,
    document: serde_json::Value,
    #[serde(default)]
    images: Vec<String>,
}

/// The whole project as text, for the clipboard.
pub fn to_json(doc: &Document) -> Result<String, String> {
    let doc = doc.without_unused_images();
    let images = doc.images.iter().map(|p| Ok(BASE64_STANDARD.encode(p.png()?))).collect::<Result<_, String>>()?;
    encode(&doc, None, images)
}

fn encode(document: &Document, source: Option<&Path>, images: Vec<String>) -> Result<String, String> {
    // Older programs would lose what they do not know, so they must not open it.
    let has = |is: fn(&Object) -> bool| document.objects().iter().any(|o| is(o));
    let is_text = |o: &Object| {
        let shapes = [o.shape.as_ref(), o.source.as_ref().map(|s| &s.shape)];
        shapes.into_iter().flatten().any(|s| matches!(s, Shape::Text(_)))
    };
    let version = match () {
        _ if has(|o| o.row.is_some() || o.morphs.is_some()) => NEWEST,
        _ if !document.references.is_empty() || has(|o| o.link.is_some()) || has(is_text) => LINKED,
        _ if has(|o| o.rig.as_ref().is_some_and(|r| !r.clips().is_empty())) => MOVING,
        _ if has(|o| o.weights.is_some() || o.rig.as_ref().is_some_and(|r| !r.poses().is_empty())) => POSED,
        _ if has(|o| o.rig.is_some()) => RIGGED,
        _ if has(|o| o.painted.is_some()) => PAINTED,
        _ => VERSION,
    };
    serde_json::to_string(&ProjectOut { format: FORMAT, version, source, document, images })
        .map_err(|e| format!("could not encode the project: {e}"))
}

/// Text for projects without pictures, otherwise a container.
fn to_bytes(doc: &Document, source: Option<&Path>) -> Result<Vec<u8>, String> {
    let doc = doc.without_unused_images();
    let text = encode(&doc, source, Vec::new())?;
    if doc.images.is_empty() {
        return Ok(text.into_bytes());
    }
    let files = doc.images.iter().map(|p| p.png()).collect::<Result<Vec<_>, _>>()?;
    Ok(container::join(text.as_bytes(), files))
}

pub fn from_json(text: &str) -> Result<Document, String> {
    decode(text, None).map(|(doc, _)| doc)
}

fn from_bytes(bytes: &[u8]) -> Result<(Document, Option<PathBuf>), String> {
    let (text, files) = if container::is_container(bytes) {
        container::split(bytes).map(|(t, f)| (t, Some(f)))?
    } else {
        (bytes, None)
    };
    let text = std::str::from_utf8(text).map_err(|_| "not a Polyonga project")?;
    decode(text, files.as_deref())
}

/// `files` are the pictures of a container.
fn decode(text: &str, files: Option<&[&[u8]]>) -> Result<(Document, Option<PathBuf>), String> {
    let mut project: ProjectIn = serde_json::from_str(text).map_err(|e| format!("not a Polyonga project: {e}"))?;
    if ![FORMAT, OLD_EXTENSION].contains(&project.format.as_str()) {
        return Err("not a Polyonga project".into());
    }
    if project.version > NEWEST {
        return Err("this project was made with a newer version of Polyonga".into());
    }
    check_numbers(&project.document)?;
    upgrade(&mut project.document, project.version);
    let mut doc: Document =
        serde_json::from_value(project.document).map_err(|e| format!("the project is damaged: {e}"))?;
    match files {
        Some(files) => doc.load_images(files)?,
        None => {
            let decode =
                |text: &String| BASE64_STANDARD.decode(text).map_err(|e| format!("the project is damaged: {e}"));
            doc.load_images(&project.images.iter().map(decode).collect::<Result<Vec<_>, _>>()?)?;
        }
    }
    doc.validate()?;
    doc.validate_links()?;
    Ok((doc, project.source))
}

/// Largest number that a model can use.
const MAX_NUMBER: f64 = 1e9;

/// Rejects numbers that become infinite inside a model, because it could be saved with
/// them but never opened again.
pub fn check_numbers(value: &serde_json::Value) -> Result<(), String> {
    use serde_json::Value;
    match value {
        Value::Number(n) if n.as_f64().is_none_or(|n| n.abs() > MAX_NUMBER) => {
            Err(format!("the number {n} is too large"))
        }
        Value::Array(list) => list.iter().try_for_each(check_numbers),
        Value::Object(map) => map.values().try_for_each(check_numbers),
        _ => Ok(()),
    }
}

pub fn save(doc: &Document, path: &Path) -> Result<(), String> {
    write_atomic(path, &to_bytes(&doc.at_rest(), None)?)
}

/// Saves a copy that remembers which file the project belongs to.
pub fn save_copy(doc: &Document, source: Option<&Path>, path: &Path) -> Result<(), String> {
    write_atomic(path, &to_bytes(&doc.at_rest(), source)?)
}

/// Loads a copy with the file it belongs to.
pub fn load_copy(path: &Path) -> Result<(Document, Option<PathBuf>), String> {
    from_bytes(&read(path)?)
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))
}

/// Loads a project; the document takes its name from the file.
pub fn load(path: &Path) -> Result<Document, String> {
    let (mut doc, _) = from_bytes(&read(path)?)?;
    if let Some(stem) = path.file_stem() {
        doc.name = stem.to_string_lossy().into_owned();
    }
    Ok(doc)
}
