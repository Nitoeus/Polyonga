//! Brushes and even surfaces.

use super::schema::{ToolDef, about, axis, flag, id, list, number, object, one_of, range, vec3};
use super::{ToolOutput, Toolbox};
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
            }),
            &["id"],
        ),
    )
}

impl Toolbox {
    pub(super) fn sculpt(&mut self, args: Sculpt) -> Result<ToolOutput, String> {
        if args.detail.is_none() && args.strokes.is_empty() {
            return Err("give strokes, a detail, or both".into());
        }
        if args.strokes.iter().map(|s| s.points.len()).sum::<usize>() > MAX_POINTS {
            return Err(format!("one call can use up to {MAX_POINTS} points"));
        }
        let doc = self.session.lock().doc().clone();
        let evaluated = self.evaluator.object(&doc, args.id);
        self.edit(|doc| {
            doc.make_editable(args.id, &evaluated)?;
            if let Some(detail) = args.detail {
                doc.remesh(args.id, detail)?;
            }
            if args.strokes.is_empty() { Ok(()) } else { doc.sculpt(args.id, &args.strokes, args.symmetry) }
        })?;
        self.report(&[args.id])
    }
}
