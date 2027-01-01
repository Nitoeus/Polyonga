//! Brushes and even surfaces.

use super::schema::{ToolDef, about, axis, flag, id, list, number, object, one_of, range, text, vec3};
use super::{ToolOutput, Toolbox, shape_keys};
use polyonga_core::ObjectId;
use polyonga_core::geometry::Axis;
use polyonga_core::sculpt::Stroke;
use serde::Deserialize;
use serde_json::json;

/// Every point of a stroke has to look for the surface, which takes a while on large meshes.
const MAX_POINTS: usize = 400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sculpt {
    id: ObjectId,
    /// Makes the surface even first, with faces of this size in meters.
    detail: Option<f32>,
    #[serde(default)]
    strokes: Vec<Stroke>,
    symmetry: Option<Axis>,
    /// The strokes only change this shape key.
    shape_key: Option<String>,
}

pub(super) fn definition() -> ToolDef {
    let stroke = json!({
        "brush": one_of(&["inflate", "flatten", "smooth", "pinch", "grab"]),
        "points": list(vec3()),
        "radius": number(),
        "strength": range(0, 1),
        "invert": about(flag(), "The opposite, such as a dent."),
        "offset": about(vec3(), "How far grab pulls."),
    });
    ToolDef::edits(
        "sculpt",
        "Shapes a surface with brushes; the object becomes a plain mesh. Shapes with few faces need detail first: the size of new, even faces, about a quarter of the smallest radius.",
        object(
            json!({
                "id": id(),
                "detail": number(),
                "strokes": about(
                    list(object(stroke, &["brush", "points", "radius"])),
                    "{\"brush\":\"inflate, flatten, smooth, pinch or grab\",\"points\":[[x,y,z]],\"radius\":0.2}. Also strength, invert, offset (for grab).",
                ),
                "symmetry": axis(),
                "shape_key": about(text(), "The strokes change only this shape key, which is made if there is none."),
            }),
            &["id"],
        ),
    )
    .more(&["symmetry", "shape_key"])
}

impl Toolbox {
    pub(super) fn sculpt(&mut self, args: Sculpt) -> Result<ToolOutput, String> {
        if args.detail.is_none() && args.strokes.is_empty() {
            return Err("give strokes, a detail, or both".into());
        }
        if args.strokes.iter().map(|s| s.points.len()).sum::<usize>() > MAX_POINTS {
            return Err(format!("one call can use up to {MAX_POINTS} points"));
        }
        let id = args.id;
        let key = args.shape_key.as_deref().map(str::trim);
        self.edit_in_steps(|steps, evaluator| {
            let before = key.map(|_| shape_keys::leave(steps, id)).transpose()?.flatten();
            let evaluated = evaluator.finished(steps.doc(), id);
            steps.edit(|doc| doc.make_editable(id, &evaluated))?;
            // New faces belong to the rest, and all keys follow it.
            if let Some(detail) = args.detail {
                steps.edit(|doc| doc.remesh(id, detail))?;
            }
            if let Some(key) = key {
                shape_keys::begin(steps, id, key)?;
            }
            if !args.strokes.is_empty() {
                steps.edit(|doc| doc.sculpt(id, &args.strokes, args.symmetry))?;
            }
            if key.is_some() { shape_keys::give_back(steps, id, before.as_deref()) } else { Ok(()) }
        })?;
        self.report(&[id])
    }
}
