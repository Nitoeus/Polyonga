//! Holes for doors and windows.

use super::schema::{ToolDef, about, id, object, one_of, range, vec3};
use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::{Hole, HoleKind, ObjectId, Surface};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutHole {
    target: ObjectId,
    kind: HoleKind,
    at: Vec3,
    width: Option<f32>,
    height: Option<f32>,
    above_bottom: Option<f32>,
    depth: Option<f32>,
}

pub(super) fn definition() -> ToolDef {
    let length = || range(0.01, 1000);
    ToolDef::edits(
        "cut_hole",
        "Cuts a door or window into a wall. The hole stays an object; deleting it closes the wall.",
        object(
            json!({
                "target": id(),
                "kind": one_of(&HoleKind::ALL.map(HoleKind::id)),
                "at": about(vec3(), "Its middle, on the wall."),
                "width": length(),
                "height": length(),
                "above_bottom": about(range(0, 1000), "Height above the bottom of the wall, instead of that of at. 0 for doors if left out."),
                "depth": about(length(), "All the way through if left out."),
            }),
            &["target", "kind", "at"],
        ),
    )
    .more(&["width", "height", "above_bottom", "depth"])
}

impl Toolbox {
    pub(super) fn cut_hole(&mut self, args: CutHole) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        doc.require(args.target)?;
        let scene = self.evaluator.scene(&doc);
        let wall = scene.iter().find(|i| i.id == args.target && !i.is_operand);
        let wall = wall.ok_or_else(|| format!("object {} is not a visible shape", args.target.0))?;
        let local = wall.world.inverse().transform_point3(args.at);
        let near = wall.mesh.tree().nearest(local, None, |_| 0.0).ok_or("this shape has no surface")?;
        let usual = Hole::new(args.kind);
        let hole = Hole {
            width: args.width.unwrap_or(usual.width),
            height: args.height.unwrap_or(usual.height),
            lift: args.above_bottom.or(usual.lift),
            depth: args.depth,
            ..usual
        };
        let can_shrink = args.width.is_none() && args.height.is_none();
        let point = wall.world.transform_point3(near.point);
        let spot = Surface::new(wall).spot(&hole, near.face, point, None, can_shrink);
        if !spot.fits {
            let room = spot.wall.room();
            return Err(format!("the hole does not fit; this side is {:.2} m wide and {:.2} m high", room.x, room.y));
        }
        let id = self.edit(|doc| doc.cut_hole(&spot, args.kind.id()))?;
        self.report(&[args.target, id])
    }
}
