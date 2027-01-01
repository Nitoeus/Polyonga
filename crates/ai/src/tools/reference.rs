//! Pictures to model after.

use super::schema::{ToolDef, about, flag, list, number, object, one_of, range, text};
use super::{ToolOutput, Toolbox};
use polyonga_core::image::Image;
use polyonga_core::{Reference, Side};
use serde::Deserialize;
use serde_json::json;
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetReference {
    view: Side,
    path: Option<PathBuf>,
    height: Option<f32>,
    center: Option<[f32; 2]>,
    opacity: Option<f32>,
    #[serde(default)]
    remove: bool,
}

pub(super) fn definition() -> ToolDef {
    ToolDef::files(
        "set_reference",
        "Shows the user a picture to model after.",
        object(
            json!({
                "view": one_of(&Side::ALL.map(Side::id)),
                "path": text(),
                "height": about(range(0.01, 1000), "Meters."),
                "center": about(list(number()), "To the right and up, in meters."),
                "opacity": range(0, 1),
                "remove": flag(),
            }),
            &["view"],
        ),
    )
    .more(&["height", "center", "opacity", "remove"])
}

impl Toolbox {
    pub(super) fn set_reference(&mut self, args: SetReference) -> Result<ToolOutput, String> {
        if args.remove {
            self.edit(|doc| {
                doc.remove_reference(args.view);
                Ok(())
            })?;
            return Ok(ToolOutput::text("removed"));
        }
        let picture = match &args.path {
            Some(path) if !path.is_absolute() => return Err("use an absolute path".into()),
            Some(path) => Some((path.file_stem().unwrap_or_default().to_string_lossy(), Image::load(path)?)),
            None => None,
        };
        let (reference, size) = self.edit(|doc| {
            if let Some((name, image)) = picture {
                doc.add_reference(args.view, &name, image)?;
            }
            let old = *doc.reference(args.view).ok_or("this view has no picture yet; give a path")?;
            let new = Reference {
                height: args.height.unwrap_or(old.height),
                center: args.center.map_or(old.center, Into::into),
                opacity: args.opacity.unwrap_or(old.opacity),
                ..old
            };
            doc.set_reference(new)?;
            Ok((new, doc.reference_size(&new)))
        })?;
        let center = reference.center.to_array();
        Ok(ToolOutput::json(json!({ "view": args.view, "size": size.to_array(), "center": center })))
    }
}
