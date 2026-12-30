//! Baking objects into one with a single picture.

use super::schema::{ToolDef, flag, ids, number, object, range, text};
use super::{ToolOutput, Toolbox};
use polyonga_core::geometry::bake::Progress;
use polyonga_core::{BAKE_SIZES, BakeJob, BakeOptions, ObjectId};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BakeObjects {
    ids: Vec<ObjectId>,
    name: Option<String>,
    size: Option<u32>,
    colors: Option<bool>,
    shadow: Option<bool>,
    strength: Option<f32>,
    distance: Option<f32>,
}

pub(super) fn definition() -> ToolDef {
    ToolDef::edits(
        "bake",
        "Makes one new object out of several, with colors, paint and soft shadows in one picture. Do this last: the originals are hidden and not followed.",
        object(
            json!({
                "ids": ids(),
                "name": text(),
                "size": { "type": "integer", "enum": BAKE_SIZES },
                "colors": flag(),
                "shadow": flag(),
                "strength": range(0, 1),
                "distance": number(),
            }),
            &["ids"],
        ),
    )
    .more(&["colors", "shadow", "strength", "distance"])
}

impl Toolbox {
    pub(super) fn bake(&mut self, args: BakeObjects) -> Result<ToolOutput, String> {
        let usual = BakeOptions::default();
        let options = BakeOptions {
            size: args.size.unwrap_or(usual.size),
            colors: args.colors.unwrap_or(usual.colors),
            shadow: args.shadow.unwrap_or(usual.shadow),
            strength: args.strength.unwrap_or(usual.strength),
            distance: args.distance.unwrap_or(usual.distance),
        };
        let (job, name, revision) = {
            let session = self.session.lock();
            let doc = session.doc();
            args.ids.iter().try_for_each(|&id| doc.require(id).map(|_| ()))?;
            let name = match (args.name, &args.ids[..]) {
                (Some(name), _) => name,
                (None, &[id]) => doc.require(id)?.name.clone(),
                (None, _) => "baked".into(),
            };
            (BakeJob::new(doc, &args.ids, options, &mut self.evaluator)?, name, session.revision())
        };
        // The editor stays usable meanwhile.
        let baked = job.run(&Progress::default()).ok_or("baking stopped unexpectedly")?;
        let density = baked.density.round();
        let id = {
            let mut session = self.session.lock();
            if session.revision() != revision {
                return Err("the project changed while baking; start again".into());
            }
            session.set_gesture(false);
            session.edit(|doc| doc.add_baked(&name, baked))?
        };
        Ok(ToolOutput::json(json!({ "id": id, "name": name, "pixels_per_meter": density, "hidden": args.ids })))
    }
}
