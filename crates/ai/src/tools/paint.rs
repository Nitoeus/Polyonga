//! Painting pictures on objects.

use super::schema::{ToolDef, about, axis, flag, id, list, number, object, one_of, range, text, vec3};
use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::geometry::Axis;
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::palette::Rgb;
use polyonga_core::{ObjectId, PaintStroke, Palette};
use serde::Deserialize;
use serde_json::json;

/// Every point of a stroke has to look for the surface and to color its surroundings.
const MAX_POINTS: usize = 1000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaintObject {
    id: ObjectId,
    strokes: Vec<Stroke>,
    symmetry: Option<Axis>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stroke {
    #[serde(default)]
    tool: PaintTool,
    color: Option<String>,
    #[serde(default)]
    points: Vec<Vec3>,
    radius: Option<f32>,
    strength: Option<f32>,
    softness: Option<f32>,
    #[serde(default)]
    everything: bool,
}

pub(super) fn definition() -> ToolDef {
    let stroke = json!({
        "tool": one_of(&["brush", "fill", "smooth", "erase"]),
        "color": about(text(), "Palette name or #rrggbb, for brush and fill."),
        "points": about(list(vec3()), "World places, moved to the surface."),
        "radius": about(number(), "Meters."),
        "strength": range(0, 1),
        "softness": range(0, 1),
        "everything": about(flag(), "Fills the whole shape."),
    });
    ToolDef::edits(
        "paint",
        "Paints a picture on a shape.",
        object(
            json!({
                "id": id(),
                "strokes": about(
                    list(object(stroke, &[])),
                    "{\"tool\":\"brush, fill, smooth or erase\",\"color\":\"red\",\"points\":[[x,y,z]],\"radius\":0.1}. Also strength, softness. Fill a background first: {\"tool\":\"fill\",\"color\":\"white\",\"everything\":true}.",
                ),
                "symmetry": axis(),
            }),
            &["id", "strokes"],
        ),
    )
}

impl Stroke {
    fn prepare(self, palette: &Palette) -> Result<PaintStroke, String> {
        let color = match self.color.as_deref() {
            Some(name) => Rgb::parse(name)
                .or_else(|| palette.find(name).map(|i| palette.get(i).color))
                .ok_or_else(|| format!("unknown color '{name}'"))?,
            None if matches!(self.tool, PaintTool::Smooth | PaintTool::Erase) => Rgb::default(),
            None => return Err("brush and fill need a color".into()),
        };
        if self.everything && self.tool != PaintTool::Fill {
            return Err("only fill can color everything".into());
        }
        Ok(PaintStroke {
            tool: self.tool,
            color: color.0,
            points: self.points,
            radius: self.radius.unwrap_or(0.0),
            strength: self.strength.unwrap_or(1.0),
            softness: self.softness.unwrap_or(0.4),
            everything: self.everything,
        })
    }
}

impl Toolbox {
    pub(super) fn paint(&mut self, args: PaintObject) -> Result<ToolOutput, String> {
        if args.strokes.is_empty() {
            return Err("give at least one stroke".into());
        }
        if args.strokes.iter().map(|s| s.points.len()).sum::<usize>() > MAX_POINTS {
            return Err(format!("one call can use up to {MAX_POINTS} points"));
        }
        let palette = self.session.lock().doc().palette.clone();
        let strokes = args.strokes.into_iter().map(|s| s.prepare(&palette)).collect::<Result<Vec<_>, _>>()?;
        let mut evaluator = std::mem::take(&mut self.evaluator);
        let result = self.edit(|doc| doc.paint(args.id, &strokes, args.symmetry, &mut evaluator));
        self.evaluator = evaluator;
        result?;
        self.report_surfaces(&[args.id])
    }
}
