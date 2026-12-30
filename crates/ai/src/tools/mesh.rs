//! Direct changes of points, edges and faces.

use super::schema::{ToolDef, about, axis, flag, id, object, steps};
use super::{ToolOutput, Toolbox, limits};
use polyonga_core::ObjectId;
use polyonga_core::geometry::{Axis, MeshOp, Plane, Shape};
use serde::Deserialize;
use serde_json::json;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditMesh {
    id: ObjectId,
    #[serde(default)]
    ops: Vec<MeshOp>,
    symmetry: Option<Axis>,
    #[serde(default)]
    apply_modifiers: bool,
    #[serde(default)]
    back_to_shape: bool,
}

const OPS: [&str; 22] = [
    "move_verts",
    "transform_verts",
    "merge_verts",
    "connect_verts",
    "bevel_verts",
    "align_verts",
    "spread_verts",
    "bevel_edges",
    "extrude_edges",
    "bridge_edges",
    "fill_holes",
    "mark_edges",
    "loop_cut",
    "cut",
    "extrude_faces",
    "inset_faces",
    "bridge_faces",
    "subdivide_faces",
    "delete_faces",
    "flip_faces",
    "paint_faces",
    "mirror_half",
];

pub(super) fn definition() -> ToolDef {
    ToolDef::edits(
        "edit_mesh",
        "Changes points, edges and faces. Read the topic edit_mesh first.",
        object(
            json!({
                "id": id(),
                "ops": about(steps("op", &OPS), "Such as {\"op\":\"extrude_faces\",\"faces\":[1],\"distance\":0.3}."),
                "apply_modifiers": flag(),
                "back_to_shape": flag(),
                "symmetry": axis(),
            }),
            &["id"],
        ),
    )
}

impl Toolbox {
    pub(super) fn edit_mesh(&mut self, args: EditMesh) -> Result<ToolOutput, String> {
        for (i, op) in args.ops.iter().enumerate() {
            limits::check_op(op).map_err(|e| format!("operation {}: {e}", i + 1))?;
        }
        let doc = self.session.lock().doc().clone();
        let evaluated = self.evaluator.object(&doc, args.id);
        if args.back_to_shape && args.apply_modifiers {
            return Err("use either back_to_shape or apply_modifiers".into());
        }
        self.edit(|doc| {
            if args.back_to_shape {
                doc.back_to_shape(args.id)?;
                if args.ops.is_empty() {
                    return Ok(());
                }
            } else if args.apply_modifiers {
                doc.make_editable(args.id, &evaluated)?;
            }
            doc.begin_mesh_edit(args.id)?;
            let plane = match (args.symmetry, &doc.require(args.id)?.shape) {
                (Some(axis), Some(Shape::Mesh(mesh))) => Some(Plane::best(mesh, axis)),
                _ => None,
            };
            for (i, op) in args.ops.iter().enumerate() {
                doc.edit_mesh_symmetric(args.id, op, plane).map_err(|e| format!("operation {}: {e}", i + 1))?;
            }
            Ok(())
        })?;
        self.report(&[args.id])
    }
}
