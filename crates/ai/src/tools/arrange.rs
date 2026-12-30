//! Lining objects up and measuring.

use super::describe::{bounds_json, short};
use super::schema::{ToolDef, axis, ids, object, one_of, vec3};
use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::ObjectId;
use polyonga_core::geometry::measure::{angle, gaps};
use polyonga_core::geometry::{Axis, Bounds, Place};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arrange {
    ids: Vec<ObjectId>,
    axis: Option<Axis>,
    to: ArrangeTo,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ArrangeTo {
    Start,
    Middle,
    End,
    Distribute,
    Ground,
    Flip,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    #[serde(default)]
    points: Vec<Vec3>,
    #[serde(default)]
    ids: Vec<ObjectId>,
}

pub(super) fn arrange_definition() -> ToolDef {
    ToolDef::edits(
        "arrange_objects",
        "start (left, bottom, back), middle and end line objects up along an axis, distribute makes gaps equal, flip mirrors, ground lets each stand on the ground.",
        object(
            json!({
                "ids": ids(),
                "axis": axis(),
                "to": one_of(&["start", "middle", "end", "distribute", "flip", "ground"]),
            }),
            &["ids", "to"],
        ),
    )
}

pub(super) fn measure_definition() -> ToolDef {
    ToolDef::reads(
        "measure",
        "Distance of two points, angle at the second of three, or gap between two objects per axis.",
        object(json!({ "points": { "type": "array", "items": vec3(), "maxItems": 3 }, "ids": ids() }), &[]),
    )
}

impl Toolbox {
    pub(super) fn arrange_objects(&mut self, args: Arrange) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        args.ids.iter().try_for_each(|&id| doc.require(id).map(|_| ()))?;
        let boxes = self.evaluator.boxes(&doc, &args.ids);
        let axis = args.axis.ok_or("give an axis: x, y or z");
        self.edit(|doc| match args.to {
            ArrangeTo::Start => doc.align(&boxes, axis?, Place::Start),
            ArrangeTo::Middle => doc.align(&boxes, axis?, Place::Middle),
            ArrangeTo::End => doc.align(&boxes, axis?, Place::End),
            ArrangeTo::Distribute => doc.distribute(&boxes, axis?),
            ArrangeTo::Ground => doc.drop_to_ground(&boxes),
            ArrangeTo::Flip => {
                let center = boxes.iter().fold(Bounds::EMPTY, |all, (_, b)| all.union(*b)).center();
                doc.flip(&doc.top_level(&args.ids), center, axis?)
            }
        })?;
        self.report(&args.ids)
    }

    pub(super) fn measure(&mut self, args: Measure) -> Result<ToolOutput, String> {
        let out: Value = match (&args.points[..], &args.ids[..]) {
            (&[a, b], []) => json!({ "distance": a.distance(b), "offset": short(b - a) }),
            (&[a, corner, b], []) => json!({
                "distances": [a.distance(corner), corner.distance(b)],
                "angle": angle(a, corner, b),
            }),
            ([], &[a, b]) => {
                let doc = self.session.lock().doc().clone();
                doc.require(a)?;
                doc.require(b)?;
                let bounds = [a, b].map(|id| self.evaluator.bounds(&doc, &[id]));
                if bounds.iter().any(|b| b.is_empty()) {
                    return Err("an object without a visible shape cannot be measured".into());
                }
                json!({
                    "gap": short(gaps(bounds[0], bounds[1])),
                    "center_distance": bounds[0].center().distance(bounds[1].center()),
                    "world_bounds": bounds.map(bounds_json),
                })
            }
            _ => return Err("give two or three points, or two ids".into()),
        };
        Ok(ToolOutput::json(out))
    }
}
