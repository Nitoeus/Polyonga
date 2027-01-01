//! Copies that are spread over a surface, or put along a line.

use super::schema::{ToolDef, about, flag, id, ids, list, object, range, vec3, whole};
use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::along::LEAST_SPACING;
use polyonga_core::scatter::MOST_COPIES;
use polyonga_core::{Ground, ObjectId, Scatter};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScatterObjects {
    pub(super) ids: Vec<ObjectId>,
    on: Option<ObjectId>,
    count: Option<usize>,
    pub(super) along: Option<Vec<Vec3>>,
    side: Option<Vec3>,
    variation: Option<f32>,
    pub(super) turns: Option<bool>,
    leans: Option<bool>,
    seed: Option<u32>,
    pub(super) spacing: Option<f32>,
    pub(super) round: Option<bool>,
    pub(super) quarters: Option<u8>,
}

impl ScatterObjects {
    /// Whether something is given that only surfaces have.
    pub(super) fn is_for_surface(&self) -> bool {
        let is_look = self.side.is_some() || self.variation.is_some() || self.leans.is_some() || self.seed.is_some();
        is_look || self.on.is_some() || self.count.is_some()
    }
}

pub(super) fn definition() -> ToolDef {
    ToolDef::edits(
        "scatter",
        "Puts linked copies on a surface or along a line, or moves the line of such a row.",
        object(
            json!({
                "ids": ids(),
                "on": id(),
                "count": id(),
                "along": about(list(vec3()), "Places that the line goes through, such as [[0,0,0],[5,0,0]], instead of on and count."),
                "side": about(vec3(), "Direction that the surface faces, up if left out."),
                "variation": about(range(0, 0.9), "Difference in size, 0.2 if left out."),
                "turns": about(flag(), "Each in another direction, or with its long side along the line; true if left out."),
                "leans": about(flag(), "Stand at a right angle to the surface instead of upright."),
                "seed": whole(0, 9999),
                "spacing": about(range(LEAST_SPACING, 1000), "Meters between copies on a line; they touch each other if left out."),
                "round": about(flag(), "The line has curves instead of corners, false if left out."),
                "quarters": about(whole(0, 3), "Of every copy on a line."),
            }),
            &["ids"],
        ),
    )
    .more(&["along", "side", "variation", "turns", "leans", "seed", "spacing", "round", "quarters"])
}

impl Toolbox {
    pub(super) fn scatter(&mut self, args: ScatterObjects) -> Result<ToolOutput, String> {
        if args.along.is_some() {
            return self.place_along(args);
        }
        let (Some(on), Some(count)) = (args.on, args.count) else {
            return Err("tell on and count for a surface, or along for a line".into());
        };
        if count == 0 || count > MOST_COPIES {
            return Err(format!("count has to be from 1 to {MOST_COPIES}"));
        }
        if args.spacing.is_some() || args.round.is_some() || args.quarters.is_some() {
            return Err("spacing, round and quarters only belong to a line; use count".into());
        }
        let doc = self.session.lock().doc().clone();
        args.ids.iter().try_for_each(|&id| doc.require(id).map(drop))?;
        doc.require(on)?;
        let scene = self.evaluator.scene(&doc);
        let shape = scene.iter().find(|i| i.id == on && !i.is_operand);
        let shape = shape.ok_or_else(|| format!("object {} is not a visible shape", on.0))?;
        let toward = args.side.unwrap_or(Vec3::Y).try_normalize().ok_or("side has to be a direction")?;
        let ground = Ground::new(shape, toward);
        let usual = Scatter::default();
        let how = Scatter {
            count,
            variation: args.variation.unwrap_or(usual.variation),
            turns: args.turns.unwrap_or(usual.turns),
            leans: args.leans.unwrap_or(usual.leans),
            seed: args.seed.unwrap_or(usual.seed),
        };
        let seeds = self.evaluator.seeds(&doc, &args.ids);
        let id = self.edit(|doc| doc.scatter(&seeds, &ground, &how, "scattered"))?;
        self.report(&[id])
    }
}
