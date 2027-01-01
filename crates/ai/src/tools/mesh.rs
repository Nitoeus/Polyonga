//! Direct changes of points, edges and faces.

use super::schema::{ToolDef, about, axis, flag, id, object, steps, text};
use super::shape_keys::{self, KeyChange};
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
    /// The operations only change this shape key.
    shape_key: Option<String>,
    mirror_key: Option<String>,
    rename_key: Option<String>,
    #[serde(default)]
    delete_key: bool,
}

impl EditMesh {
    fn key_change(&self) -> KeyChange<'_> {
        KeyChange {
            mirror: self.mirror_key.as_deref(),
            axis: self.symmetry,
            rename: self.rename_key.as_deref(),
            delete: self.delete_key,
        }
    }

    fn check(&self) -> Result<(), String> {
        if self.back_to_shape && self.apply_modifiers {
            return Err("use either back_to_shape or apply_modifiers".into());
        }
        let change = self.key_change();
        if change.is_some() && self.shape_key.is_none() {
            return Err("name the key in shape_key to mirror, rename or delete it".into());
        }
        if change.delete && !(self.ops.is_empty() && change.mirror.is_none() && change.rename.is_none()) {
            return Err("delete_key cannot be used together with other changes of the key".into());
        }
        for (i, op) in self.ops.iter().enumerate() {
            let fits_key = if self.shape_key.is_some() { shape_keys::check_op(op) } else { Ok(()) };
            fits_key.and_then(|()| limits::check_op(op)).map_err(|e| format!("operation {}: {e}", i + 1))?;
        }
        Ok(())
    }
}

const OPS: [&str; 24] = [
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
    "slide_edges",
    "cut",
    "plane_cut",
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
                "shape_key": about(text(), "The operations change only this shape key, which is made if there is none."),
                "mirror_key": about(text(), "Name of a new key for the other side, mirrored across symmetry or x."),
                "rename_key": about(text(), "New name."),
                "delete_key": flag(),
            }),
            &["id"],
        ),
    )
    .more(&["apply_modifiers", "back_to_shape", "symmetry", "shape_key", "mirror_key", "rename_key", "delete_key"])
}

impl Toolbox {
    pub(super) fn edit_mesh(&mut self, args: EditMesh) -> Result<ToolOutput, String> {
        args.check()?;
        let (id, change) = (args.id, args.key_change());
        let key = args.shape_key.as_deref().map(str::trim);
        self.edit_in_steps(|steps, evaluator| {
            let before = key.map(|_| shape_keys::leave(steps, id)).transpose()?.flatten();
            if args.back_to_shape {
                steps.edit(|doc| doc.back_to_shape(id))?;
                if args.ops.is_empty() && key.is_none() {
                    return Ok(());
                }
            } else if args.apply_modifiers {
                let evaluated = evaluator.finished(steps.doc(), id);
                steps.edit(|doc| doc.make_editable(id, &evaluated))?;
            }
            steps.edit(|doc| doc.begin_mesh_edit(id))?;
            let plane = match (args.symmetry, &steps.doc().require(id)?.shape) {
                (Some(axis), Some(Shape::Mesh(mesh))) => Some(Plane::best(mesh, axis)),
                _ => None,
            };
            if let Some(key) = key {
                // Only changes of the form make a new key, so that a wrong name is noticed.
                if change.is_some() && args.ops.is_empty() {
                    shape_keys::known_in(steps.doc(), id, key)?;
                }
                shape_keys::begin(steps, id, key)?;
            }
            for (i, op) in args.ops.iter().enumerate() {
                let result = steps.edit(|doc| doc.edit_mesh_symmetric(id, op, plane).map(drop));
                result.map_err(|e| format!("operation {}: {e}", i + 1))?;
            }
            if let Some(key) = key {
                change.apply(steps, id, key)?;
                let renamed = change.rename.map(str::trim).filter(|_| before.as_deref() == Some(key));
                shape_keys::give_back(steps, id, renamed.or(before.as_deref()))?;
            }
            Ok(())
        })?;
        self.report(&[id])
    }
}
