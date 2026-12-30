//! Ready-made parts and the kits that hold them.

use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::library::{Library, slug};
use polyonga_core::{Lang, ObjectId};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddPart {
    part: String,
    #[serde(default)]
    position: Vec3,
    rotation: Option<Vec3>,
    scale: Option<Vec3>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePart {
    ids: Vec<ObjectId>,
    kit: String,
    name: String,
    #[serde(default)]
    overwrite: bool,
}

impl Toolbox {
    pub(super) fn add_part(&mut self, args: AddPart) -> Result<ToolOutput, String> {
        let library = Library::load();
        let part = library.find(&args.part).ok_or_else(|| format!("unknown part '{}'; see get_catalog", args.part))?;
        let id = self.edit(|doc| {
            let id = doc.add_part(part, args.position, Lang::En)?;
            let mut transform = doc.require(id)?.transform;
            transform.rotation = args.rotation.unwrap_or(transform.rotation);
            transform.scale = args.scale.unwrap_or(transform.scale);
            doc.set_transform(id, transform)?;
            Ok(id)
        })?;
        self.session.lock().selection = vec![id];
        self.report(&[id])
    }

    pub(super) fn save_part(&mut self, args: SavePart) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        args.ids.iter().try_for_each(|&id| doc.require(id).map(drop))?;
        let mut library = Library::load();
        let key = format!("{}/{}", slug(&args.kit), slug(&args.name));
        if library.find(&key).is_some() && !args.overwrite {
            return Err(format!("the part {key} already exists; ask the user before setting overwrite"));
        }
        library.save_part(&doc, &args.ids, &args.kit, &args.name)?;
        let mut objects = args.ids.iter().flat_map(|&id| doc.subtree(id)).filter_map(|id| doc.get(id));
        let is_reduced = objects.any(|o| o.texture.is_some() || o.rig.is_some());
        let note = if is_reduced { "; textures, paint and skeletons are not part of it" } else { "" };
        Ok(ToolOutput::text(format!("saved as {key}{note}")))
    }

    pub(super) fn import_kit(&mut self, path: &Path) -> Result<ToolOutput, String> {
        let mut library = Library::load();
        let id = library.import(path)?;
        let kit = library.kits.iter().find(|k| k.id == id).ok_or("the kit has no id")?;
        let parts: Vec<_> = kit.parts.iter().map(|p| format!("{id}/{}", p.id)).collect();
        Ok(ToolOutput::text(format!("added the parts {}", parts.join(", "))))
    }
}
