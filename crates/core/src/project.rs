use crate::document::Document;
use crate::paths::write_atomic;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const EXTENSION: &str = "polyonga";
const FORMAT: &str = "polyonga";
/// Name of the program before it became Polyonga; its projects still open.
pub const OLD_EXTENSION: &str = "polykit";
const VERSION: u32 = 1;

#[derive(Serialize)]
struct ProjectOut<'a> {
    format: &'a str,
    version: u32,
    document: &'a Document,
}

#[derive(Deserialize)]
struct ProjectIn {
    format: String,
    version: u32,
    document: serde_json::Value,
}

pub fn to_json(doc: &Document) -> Result<String, String> {
    serde_json::to_string(&ProjectOut { format: FORMAT, version: VERSION, document: doc })
        .map_err(|e| format!("could not encode the project: {e}"))
}

pub fn from_json(text: &str) -> Result<Document, String> {
    let project: ProjectIn = serde_json::from_str(text).map_err(|e| format!("not a Polyonga project: {e}"))?;
    if ![FORMAT, OLD_EXTENSION].contains(&project.format.as_str()) {
        return Err("not a Polyonga project".into());
    }
    if project.version > VERSION {
        return Err("this project was made with a newer version of Polyonga".into());
    }
    check_numbers(&project.document)?;
    let mut doc: Document =
        serde_json::from_value(project.document).map_err(|e| format!("the project is damaged: {e}"))?;
    doc.validate()?;
    Ok(doc)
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
    write_atomic(path, to_json(doc)?.as_bytes())
}

/// Loads a project; the document takes its name from the file.
pub fn load(path: &Path) -> Result<Document, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let mut doc = from_json(&text)?;
    if let Some(stem) = path.file_stem() {
        doc.name = stem.to_string_lossy().into_owned();
    }
    Ok(doc)
}
