//! Small projects that show what is possible. They are described instead of stored, so they
//! always have the current file format and names in the language of the user.

use crate::clip::Starter;
use crate::document::Document;
use crate::eval::Evaluator;
use crate::library::Library;
use crate::spec::ObjectSpec;
use crate::text::{Lang, LocalText};
use glam::Vec3;
use polyonga_geometry::rig::fit::Template;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub id: String,
    pub name: LocalText,
    /// Ready-made parts.
    #[serde(default)]
    parts: Vec<Placed>,
    #[serde(default)]
    objects: Vec<ObjectSpec>,
    /// Movements of the first part, which gets the skeleton of a person.
    #[serde(default)]
    clips: Vec<Movement>,
    /// Colors that let light through.
    #[serde(default)]
    opacity: BTreeMap<String, f32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Placed {
    part: String,
    #[serde(default)]
    position: Vec3,
    /// Degrees around the vertical axis.
    #[serde(default)]
    turn: f32,
    #[serde(default = "one")]
    scale: f32,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Movement {
    #[serde(rename = "move")]
    kind: String,
    name: LocalText,
}

static EXAMPLES: LazyLock<Vec<Example>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/examples.json")).expect("the examples are valid")
});

impl Example {
    pub fn all() -> &'static [Self] {
        &EXAMPLES
    }

    pub fn find(id: &str) -> Result<&'static Self, String> {
        let known = || Self::all().iter().map(|e| e.id.as_str()).collect::<Vec<_>>().join(", ");
        Self::all().iter().find(|e| e.id == id).ok_or_else(|| format!("unknown example: {id}, only {}", known()))
    }

    /// Whether it is about movement.
    pub fn has_clips(&self) -> bool {
        !self.clips.is_empty()
    }

    pub fn build(&self, library: &Library, lang: Lang) -> Result<Document, String> {
        let mut doc = Document { name: self.name.get(lang).to_owned(), ..Document::default() };
        for (color, &opacity) in &self.opacity {
            let swatch = usize::from(doc.palette.resolve(color)?);
            doc.palette.swatches[swatch].opacity = opacity;
        }
        for placed in &self.parts {
            let part = library.find(&placed.part).ok_or_else(|| format!("unknown part '{}'", placed.part))?;
            let id = doc.add_part(part, placed.position, lang)?;
            let transform = &mut doc.get_mut(id)?.transform;
            transform.rotation.y += placed.turn;
            transform.scale *= placed.scale;
        }
        for spec in &self.objects {
            doc.add_spec(spec, None)?;
        }
        if self.has_clips() {
            let first = doc.objects().first().ok_or("the example is empty")?.id;
            let root = doc.add_rig(&[first], Template::Person, self.name.get(lang), &mut Evaluator::default())?;
            let unit = doc.rig_space(root).unit;
            for clip in &self.clips {
                let starter = Starter::ALL.into_iter().find(|s| s.kind() == clip.kind);
                let starter = starter.ok_or_else(|| format!("unknown movement '{}'", clip.kind))?;
                doc.edit_rig(root, |rig| rig.add_starter(starter, clip.name.get(lang), unit))?;
            }
        }
        Ok(doc)
    }
}
