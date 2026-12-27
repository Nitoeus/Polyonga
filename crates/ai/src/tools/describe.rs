use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::{Document, Evaluator, ObjectId};
use serde::Deserialize;
use serde_json::{Value, json};

/// Larger meshes would fill the model's context without helping it.
const MAX_LISTED_FACES: usize = 600;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetObject {
    id: ObjectId,
    #[serde(default)]
    include_mesh: bool,
}

/// Three decimals keep the listing short.
pub(super) fn short(v: Vec3) -> [f64; 3] {
    v.to_array().map(|x| (f64::from(x) * 1000.0).round() / 1000.0)
}

pub(super) fn bounds_json(bounds: Bounds) -> Value {
    if bounds.is_empty() { Value::Null } else { json!({ "min": short(bounds.min), "max": short(bounds.max) }) }
}

fn summary(doc: &Document, evaluator: &mut Evaluator, id: ObjectId) -> Result<Value, String> {
    let object = doc.require(id)?;
    let mut out = json!({
        "id": id,
        "name": object.name,
        "kind": object.shape.as_ref().map_or("group", Shape::kind),
        "position": short(object.transform.position),
        "world_bounds": bounds_json(evaluator.bounds(doc, &[id])),
    });
    if let Some(parent) = object.parent {
        out["parent"] = json!(parent);
    }
    if !object.visible {
        out["visible"] = json!(false);
    }
    if let Some(e) = &evaluator.object(doc, id).error {
        out["problem"] = json!(e);
    }
    Ok(out)
}

impl Toolbox {
    pub(super) fn get_scene(&mut self) -> Result<ToolOutput, String> {
        let (doc, selection, path) = {
            let session = self.session.lock();
            (session.doc().clone(), session.selection.clone(), session.path.clone())
        };
        let operands = doc.operands();
        let mut objects = Vec::new();
        for object in doc.objects() {
            let mut entry = summary(&doc, &mut self.evaluator, object.id)?;
            if let Some(target) = operands.get(&object.id) {
                entry["boolean_operand_of"] = json!(target);
            }
            objects.push(entry);
        }
        Ok(ToolOutput::json(&json!({
            "project": doc.name,
            "file": path,
            "objects": objects,
            "selected_by_user": selection,
        })))
    }

    pub(super) fn get_object(&mut self, args: GetObject) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let object = doc.require(args.id)?;
        let mut out = summary(&doc, &mut self.evaluator, args.id)?;
        out["rotation"] = json!(short(object.transform.rotation));
        out["scale"] = json!(short(object.transform.scale));
        out["centered"] = json!(object.centered);
        out["modifiers"] = json!(object.modifiers);
        out["colors"] = object.colors.iter().map(|&c| doc.palette.get(c).name.clone()).collect();
        out["children"] = doc.children(Some(args.id)).map(|c| json!(c.id)).collect();
        if !matches!(object.shape, Some(Shape::Mesh(_)) | None) {
            out["shape"] = json!(object.shape);
        }
        if args.include_mesh {
            let evaluated = self.evaluator.object(&doc, args.id);
            let mesh = &evaluated.mesh;
            if mesh.faces.len() > MAX_LISTED_FACES {
                return Err(format!(
                    "the mesh has {} faces, more than the {MAX_LISTED_FACES} that can be listed",
                    mesh.faces.len()
                ));
            }
            out["vertices"] = mesh.positions.iter().map(|&p| json!(short(p))).collect();
            out["faces"] = (0..mesh.faces.len())
                .map(|f| {
                    json!({
                        "verts": mesh.faces[f].verts,
                        "normal": short(mesh.face_normal(f)),
                        "color": doc.palette.get(evaluated.swatches[f]).name,
                    })
                })
                .collect();
        }
        Ok(ToolOutput::json(&out))
    }

    /// Short report about objects that were just added or changed.
    pub(super) fn report(&mut self, ids: &[ObjectId]) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let objects = ids.iter().map(|&id| summary(&doc, &mut self.evaluator, id)).collect::<Result<Vec<_>, _>>()?;
        Ok(ToolOutput::json(&json!({ "objects": objects })))
    }
}
