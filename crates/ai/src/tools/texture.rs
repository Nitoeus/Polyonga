//! Flat surfaces and the pictures on them.

use super::schema::{ToolDef, about, flag, ids, object, one_of, range, text};
use super::{ToolOutput, Toolbox};
use polyonga_core::image::Image;
use polyonga_core::{Document, Evaluator, Object, ObjectId, Pattern, Texture, Unwrap};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Simple {
    None,
    Checker,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnwrapObjects {
    ids: Vec<ObjectId>,
    angle: Option<f32>,
    gap: Option<f32>,
    texture: Option<Simple>,
    repeat: Option<f32>,
    #[serde(default)]
    remove: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetTexture {
    ids: Vec<ObjectId>,
    path: PathBuf,
    repeat: Option<f32>,
}

pub(super) fn definitions() -> [ToolDef; 2] {
    let repeat = || range(0.01, 1000);
    [
        ToolDef::edits(
            "unwrap",
            "Lays surfaces flat for pictures (UVs). A stretch above 1.5 needs a smaller angle.",
            object(
                json!({
                    "ids": ids(),
                    "angle": about(range(1, 85), "Cuts at sharper edges."),
                    "gap": about(range(0, 64), "Pixels."),
                    "texture": one_of(&["none", "checker"]),
                    "repeat": repeat(),
                    "remove": flag(),
                }),
                &["ids"],
            ),
        )
        .more(&["gap", "repeat", "remove"]),
        ToolDef::files(
            "set_texture",
            "Puts a PNG picture on shapes.",
            object(
                json!({ "ids": ids(), "path": about(text(), "Absolute path."), "repeat": repeat() }),
                &["ids", "path"],
            ),
        ),
    ]
}

/// What an object tells about its surface. `None` when it is not laid flat.
pub(super) fn describe(doc: &Document, evaluator: &mut Evaluator, object: &Object) -> Option<Value> {
    let unwrap = object.unwrap?;
    let mesh = evaluator.object(doc, object.id);
    let uvs = mesh.uvs.as_ref()?;
    let mut out = json!({
        "angle": unwrap.angle,
        "gap": unwrap.gap,
        "pieces": uvs.pieces,
        "overlaps": uvs.overlaps,
        "largest_stretch": (uvs.most_stretch() * 100.0).round() / 100.0,
    });
    if let Some(cover) = evaluator.cover(doc, object) {
        out["texture"] = json!(cover.picture.name);
        out["repeat"] = json!(cover.repeat);
        if object.painted.is_some() {
            out["paint"] = json!(if cover.is_carried { "moved to the changed faces" } else { "in place" });
        }
    }
    Some(out)
}

impl Toolbox {
    pub(super) fn unwrap_objects(&mut self, args: UnwrapObjects) -> Result<ToolOutput, String> {
        self.edit(|doc| {
            args.ids.iter().try_for_each(|&id| {
                if args.remove {
                    return doc.remove_unwrap(id);
                }
                let object = doc.require(id)?;
                let (old, mut texture) = (object.unwrap.unwrap_or_default(), object.texture);
                match args.texture {
                    Some(Simple::None) => texture = None,
                    Some(Simple::Checker) => {
                        let repeat = texture.map_or(1.0, |t| t.repeat);
                        texture = Some(Texture { pattern: Pattern::Checker, repeat });
                    }
                    None => {}
                }
                if let (Some(texture), Some(repeat)) = (&mut texture, args.repeat) {
                    texture.repeat = repeat;
                }
                doc.unwrap_object(
                    id,
                    Unwrap { angle: args.angle.unwrap_or(old.angle), gap: args.gap.unwrap_or(old.gap) },
                )?;
                doc.set_texture(id, texture)
            })
        })?;
        self.report_surfaces(&args.ids)
    }

    pub(super) fn set_texture(&mut self, args: SetTexture) -> Result<ToolOutput, String> {
        if !args.path.is_absolute() {
            return Err("use an absolute path".into());
        }
        let image = Image::load(&args.path)?;
        let name = args.path.file_stem().unwrap_or_default().to_string_lossy();
        self.edit(|doc| {
            let pattern = Pattern::Image(doc.add_image(&name, image));
            args.ids.iter().try_for_each(|&id| {
                let old = doc.require(id)?.texture;
                let repeat = args.repeat.or(old.map(|t| t.repeat)).unwrap_or(1.0);
                doc.set_texture(id, Some(Texture { pattern, repeat }))
            })
        })?;
        self.report_surfaces(&args.ids)
    }

    pub(super) fn report_surfaces(&mut self, ids: &[ObjectId]) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let mut objects = Vec::new();
        for &id in ids {
            let object = doc.require(id)?;
            let unwrap = describe(&doc, &mut self.evaluator, object);
            objects.push(json!({ "id": id, "name": object.name, "unwrap": unwrap }));
        }
        Ok(ToolOutput::json(json!({ "objects": objects })))
    }
}
