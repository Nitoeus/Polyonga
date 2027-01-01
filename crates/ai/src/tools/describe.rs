use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::geometry::{Bounds, Shape};
use polyonga_core::{Document, Evaluated, Evaluator, ObjectId};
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

/// Triangles of an object and everything below it, without what only cuts other shapes.
fn triangles(doc: &Document, evaluator: &mut Evaluator, id: ObjectId) -> usize {
    let own = evaluator.object(doc, id).mesh.triangle_count();
    let operands: Vec<_> = doc.get(id).into_iter().flat_map(|o| o.boolean_operands()).collect();
    let children = doc.children(Some(id)).filter(|c| c.visible && !operands.contains(&c.id));
    own + children.map(|c| triangles(doc, evaluator, c.id)).sum::<usize>()
}

fn summary(doc: &Document, evaluator: &mut Evaluator, id: ObjectId) -> Result<Value, String> {
    let object = doc.require(id)?;
    let mut out = json!({
        "id": id,
        "name": object.name,
        "kind": object.shape.as_ref().map_or("group", Shape::kind),
        "position": short(object.transform.position),
        "world_bounds": bounds_json(evaluator.bounds(doc, &[id])),
        "triangles": triangles(doc, evaluator, id),
    });
    if let Some(parent) = object.parent {
        out["parent"] = json!(parent);
    }
    if !object.visible {
        out["visible"] = json!(false);
    }
    if let Some(rig) = &object.rig {
        out["bones"] = json!(rig.bones().len());
    }
    if !object.morphs().is_empty() {
        out["shape_keys"] = json!(object.morphs().len());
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
        Ok(ToolOutput::json(json!({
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
        out["size"] = json!(short(self.evaluator.size(&doc, args.id)));
        out["centered"] = json!(object.centered);
        out["smooth"] = json!(object.smooth);
        out["modifiers"] = json!(object.modifiers);
        out["colors"] = object.colors.iter().map(|&c| doc.palette.get(c).name.clone()).collect();
        out["children"] = doc.children(Some(args.id)).map(|c| json!(c.id)).collect();
        let linked = doc.linked_with(args.id);
        if !linked.is_empty() {
            out["linked"] = json!(linked);
        }
        if let Some((group, row)) = doc.row_of(args.id) {
            if group == args.id {
                out["row"] = super::along::describe(&doc, group, row);
            } else {
                out["in_row"] = json!(group);
            }
        }
        if !object.morphs().is_empty() {
            out["shape_keys"] = super::shape_keys::describe(object);
        }
        if !matches!(object.shape, Some(Shape::Mesh(_)) | None) {
            out["shape"] = json!(object.shape);
            // The outlines of a text are long and follow from the rest.
            out["shape"].as_object_mut().map(|shape| shape.remove("letters"));
        }
        if let Some(unwrap) = super::texture::describe(&doc, &mut self.evaluator, object) {
            out["unwrap"] = unwrap;
        }
        if let Some(rig) = &object.rig {
            out["bones"] = super::rig::describe(&doc, args.id, rig);
            out["poses"] = json!(super::rig::poses(rig));
            if !rig.clips().is_empty() {
                out["clips"] = super::clips::list(rig);
            }
        }
        let followed = object.follows.and_then(|b| doc.rig_of(args.id)?.1.get(b));
        if let Some(bone) = followed {
            out["follows_bone"] = json!(bone.name);
        }
        if object.weights.is_some() {
            out["weights"] = super::weights::describe(&doc, &mut self.evaluator, args.id);
        }
        if let Some(source) = &object.source {
            out["made_from"] = json!(source.shape.kind());
        }
        if args.include_mesh {
            let evaluated = Evaluated::base(object);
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
            if !mesh.sharp.is_empty() {
                out["sharp_edges"] = json!(mesh.sharp);
            }
        }
        Ok(ToolOutput::json(out))
    }

    /// Short report about objects that were just added or changed.
    pub(super) fn report(&mut self, ids: &[ObjectId]) -> Result<ToolOutput, String> {
        self.report_with(ids, &[])
    }

    /// Report with things that the user should know.
    pub(super) fn report_with(&mut self, ids: &[ObjectId], notes: &[&str]) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let objects = ids.iter().map(|&id| summary(&doc, &mut self.evaluator, id)).collect::<Result<Vec<_>, _>>()?;
        let mut report = json!({ "objects": objects });
        if !notes.is_empty() {
            report["notes"] = json!(notes);
        }
        Ok(ToolOutput::json(report))
    }
}
