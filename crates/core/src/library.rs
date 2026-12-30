use crate::document::Document;
use crate::eval::Evaluator;
use crate::migrate::{VERSION, upgrade};
use crate::object::ObjectId;
use crate::paths::{data_dir, write_atomic};
use crate::spec::ObjectSpec;
use crate::text::{Lang, LocalText};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Counts how often a kit was stored, so that every open library notices.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// A reusable model made of one or more objects.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    pub name: LocalText,
    pub objects: Vec<ObjectSpec>,
}

/// A named set of parts, stored as one JSON file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Kit {
    pub id: String,
    /// Kits without a version come from before version 2.
    #[serde(default = "first")]
    pub version: u32,
    pub name: LocalText,
    pub parts: Vec<Part>,
    /// Set for kits loaded from the user's folder.
    #[serde(skip)]
    pub path: Option<PathBuf>,
}

fn first() -> u32 {
    1
}

const BUILTIN: [&str; 7] = [
    include_str!("../../../assets/kits/building.json"),
    include_str!("../../../assets/kits/nature.json"),
    include_str!("../../../assets/kits/furniture.json"),
    include_str!("../../../assets/kits/vehicles.json"),
    include_str!("../../../assets/kits/weapons.json"),
    include_str!("../../../assets/kits/characters.json"),
    include_str!("../../../assets/kits/dungeon.json"),
];

pub struct Library {
    pub kits: Vec<Kit>,
    /// Problems found while loading user kits.
    pub warnings: Vec<String>,
    dir: PathBuf,
    /// Value of `CHANGES` that this library knows.
    seen: u64,
}

impl Library {
    pub fn load() -> Self {
        Self::load_from(data_dir().join("kits"))
    }

    pub fn load_from(dir: PathBuf) -> Self {
        let seen = CHANGES.load(Ordering::Acquire);
        let mut kits: Vec<Kit> = BUILTIN.iter().map(|text| parse_kit(text).expect("built-in kits are valid")).collect();
        let mut warnings = Vec::new();
        let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
            Ok(entries) => entries.filter_map(|e| Some(e.ok()?.path())).collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => {
                warnings.push(format!("could not read {}: {e}", dir.display()));
                Vec::new()
            }
        };
        files.retain(|p| p.extension().is_some_and(|e| e == "json"));
        files.sort();
        for path in files {
            match load_kit(&path) {
                Ok(kit) if kits.iter().any(|k| k.id == kit.id) => {
                    warnings.push(format!("{}: a kit named '{}' already exists", path.display(), kit.id));
                }
                Ok(kit) => kits.push(kit),
                Err(e) => warnings.push(e),
            }
        }
        Self { kits, warnings, dir, seen }
    }

    /// Reads the kits again when an AI has stored one in the meantime. Returns whether it did.
    pub fn refresh(&mut self) -> bool {
        let is_old = self.is_old();
        if is_old {
            *self = Self::load_from(std::mem::take(&mut self.dir));
        }
        is_old
    }

    fn is_old(&self) -> bool {
        self.seen != CHANGES.load(Ordering::Acquire)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Finds a part by `kit/part`.
    pub fn find(&self, key: &str) -> Option<&Part> {
        let (kit, part) = key.split_once('/')?;
        self.kits.iter().find(|k| k.id == kit)?.parts.iter().find(|p| p.id == part)
    }

    /// Copies a kit file into the user's folder.
    pub fn import(&mut self, path: &Path) -> Result<String, String> {
        let mut kit = load_kit(path)?;
        if self.kits.iter().any(|k| k.id == kit.id) {
            return Err(format!("a kit named '{}' already exists", kit.id));
        }
        self.store(&mut kit)?;
        let name = kit.id.clone();
        self.kits.push(kit);
        Ok(name)
    }

    /// Saves objects as a part. The kit is created when it does not exist yet.
    pub fn save_part(&mut self, doc: &Document, ids: &[ObjectId], kit: &str, name: &str) -> Result<(), String> {
        let (kit, name) = (kit.trim(), name.trim());
        let kit_id = slug(kit);
        let part_id = slug(name);
        if kit_id.is_empty() || part_id.is_empty() {
            return Err("the kit and the part need a name".into());
        }
        if self.kits.iter().any(|k| k.id == kit_id && k.path.is_none()) {
            return Err("built-in kits cannot be changed; pick another kit name".into());
        }
        let mut evaluator = Evaluator::default();
        let ids = doc.top_level(ids);
        let bounds = evaluator.bounds(doc, &ids);
        if bounds.is_empty() {
            return Err("select at least one visible object".into());
        }
        // The part's origin is the middle of its footprint.
        let origin = Vec3::new(bounds.center().x, bounds.min.y, bounds.center().z);
        let mut flat = doc.clone();
        let mut objects = Vec::new();
        for id in ids {
            flat.reparent(id, None)?;
            let mut spec = flat.to_spec(id, &mut evaluator)?;
            spec.position -= origin;
            objects.push(spec);
        }
        let part = Part { id: part_id, name: LocalText::same(name), objects };
        let mut updated = match self.kits.iter().find(|k| k.id == kit_id) {
            Some(kit) => kit.clone(),
            None => Kit { id: kit_id, version: VERSION, name: LocalText::same(kit), parts: Vec::new(), path: None },
        };
        updated.parts.retain(|p| p.id != part.id);
        updated.parts.push(part);
        self.store(&mut updated)?;
        self.kits.retain(|k| k.id != updated.id);
        self.kits.push(updated);
        Ok(())
    }

    fn store(&mut self, kit: &mut Kit) -> Result<(), String> {
        let is_old = self.is_old();
        let path = self.dir.join(format!("{}.json", slug(&kit.id)));
        let text = serde_json::to_string_pretty(&kit).map_err(|e| format!("could not encode the kit: {e}"))?;
        write_atomic(&path, text.as_bytes())?;
        kit.path = Some(path);
        let now = CHANGES.fetch_add(1, Ordering::AcqRel) + 1;
        if !is_old {
            self.seen = now;
        }
        Ok(())
    }
}

impl Document {
    /// Adds a part. Several objects are wrapped in a group.
    pub fn add_part(&mut self, part: &Part, position: Vec3, lang: Lang) -> Result<ObjectId, String> {
        let name = part.name.get(lang).to_owned();
        let mut spec = match &part.objects[..] {
            [single] => single.clone(),
            many => ObjectSpec { children: many.to_vec(), ..ObjectSpec::default() },
        };
        spec.name = name;
        spec.position += position;
        self.add_spec(&spec, None)
    }
}

fn parse_kit(text: &str) -> Result<Kit, String> {
    let mut value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let version = value.get("version").and_then(serde_json::Value::as_u64).unwrap_or(1);
    if version > u64::from(VERSION) {
        return Err("it was made with a newer version of Polyonga".into());
    }
    upgrade(&mut value, version as u32);
    let mut kit: Kit = serde_json::from_value(value).map_err(|e| e.to_string())?;
    kit.version = VERSION;
    Ok(kit)
}

fn load_kit(path: &Path) -> Result<Kit, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let mut kit = parse_kit(&text).map_err(|e| format!("{} is not a part kit: {e}", path.display()))?;
    if slug(&kit.id).is_empty() {
        return Err(format!("{}: the kit has no id", path.display()));
    }
    // A dry run catches bad colors and broken meshes before the kit is offered.
    for part in &kit.parts {
        let result = Document::default().add_part(part, Vec3::ZERO, Lang::En);
        result.map_err(|e| format!("{}: part '{}': {e}", path.display(), part.id))?;
    }
    kit.path = Some(path.to_owned());
    Ok(kit)
}

/// File-safe lowercase name. Turkish letters map to their plain form.
pub fn slug(text: &str) -> String {
    let mapped = text.trim().chars().flat_map(char::to_lowercase).filter_map(|c| match c {
        'ç' => Some('c'),
        'ğ' => Some('g'),
        'ı' => Some('i'),
        'ö' => Some('o'),
        'ş' => Some('s'),
        'ü' => Some('u'),
        '\u{307}' => None,
        c if c.is_ascii_alphanumeric() => Some(c),
        _ => Some('_'),
    });
    mapped.collect::<String>().trim_matches('_').to_owned()
}
