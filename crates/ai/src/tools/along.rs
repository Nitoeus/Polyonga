//! Copies that are put along a line, which is the other half of the tool that scatters.

use super::describe::short;
use super::scatter::ScatterObjects;
use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::along::LEAST_SPACING;
use polyonga_core::{Along, Document, ObjectId, Path, Row};
use serde_json::{Value, json};

const MOST_POINTS: usize = 200;

/// Real length of a meter along a line, which is not one when its row was made larger.
fn scale(doc: &Document, group: ObjectId, points: &[Vec3], is_round: bool) -> f32 {
    Path::new(points, is_round).scale(&doc.world_matrix(group))
}

/// The line of a row in the words of the tool, with its places in the world.
pub(super) fn describe(doc: &Document, group: ObjectId, row: &Row) -> Value {
    let world = doc.world_matrix(group);
    let spacing = f64::from(row.how.spacing * scale(doc, group, &row.points, row.how.is_round));
    json!({
        "along": row.points.iter().map(|&p| short(world.transform_point3(p))).collect::<Vec<_>>(),
        "spacing": (spacing * 1000.0).round() / 1000.0,
        "turns": row.how.turns,
        "round": row.how.is_round,
        "quarters": row.how.quarters,
    })
}

/// Moves the line of a row. Settings that are left out stay.
fn change(doc: &mut Document, group: ObjectId, points: &[Vec3], args: &ScatterObjects) -> Result<(), String> {
    let old = doc.require(group)?.row.as_ref().ok_or("this is no row along a line")?.how;
    let to_row = doc.world_matrix(group).inverse();
    let points: Vec<Vec3> = points.iter().map(|&p| to_row.transform_point3(p)).collect();
    let is_round = args.round.unwrap_or(old.is_round);
    let how = Along {
        spacing: args.spacing.map_or(old.spacing, |meters| meters / scale(doc, group, &points, is_round)),
        turns: args.turns.unwrap_or(old.turns),
        is_round,
        quarters: args.quarters.unwrap_or(old.quarters),
    };
    doc.change_row(group, &points, &how)
}

impl Toolbox {
    pub(super) fn place_along(&mut self, args: ScatterObjects) -> Result<ToolOutput, String> {
        if args.is_for_surface() {
            return Err("on, count, side, variation, leans and seed do not belong to a line; use spacing".into());
        }
        let points = args.along.as_deref().unwrap_or_default();
        if points.len() > MOST_POINTS {
            return Err(format!("a line can go through at most {MOST_POINTS} places"));
        }
        let doc = self.session.lock().doc().clone();
        args.ids.iter().try_for_each(|&id| doc.require(id).map(drop))?;
        if let [id] = args.ids[..]
            && let Some((group, _)) = doc.row_of(id)
        {
            self.edit(|doc| change(doc, group, points, &args))?;
            return self.report(&[group]);
        }
        let unit = self.evaluator.unit(&doc, &args.ids).ok_or("these objects have no visible shape")?;
        let mut how = Along {
            spacing: 0.0,
            turns: args.turns.unwrap_or(true),
            is_round: args.round.unwrap_or(false),
            quarters: args.quarters.unwrap_or(0),
        };
        how.spacing = args.spacing.unwrap_or(unit.length(&how)).max(LEAST_SPACING);
        let id = self.edit(|doc| doc.along(&unit, points, &how, "row"))?;
        self.report(&[id])
    }
}
