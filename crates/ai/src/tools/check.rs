use super::{ToolOutput, Toolbox};
use polyonga_core::geometry::Shape;
use polyonga_core::geometry::check::{Report, check};
use polyonga_core::{Document, Evaluator, ObjectId, Session};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckMesh {
    ids: Option<Vec<ObjectId>>,
    #[serde(default)]
    repair: bool,
}

impl Toolbox {
    pub(super) fn check_mesh(&mut self, args: CheckMesh) -> Result<ToolOutput, String> {
        let doc = self.session.lock().doc().clone();
        let ids = shapes(&doc, args.ids.as_deref())?;
        let mut reports = self.reports(&doc, &ids);
        let broken: Vec<ObjectId> = reports.iter().filter(|(_, r)| !r.is_clean()).map(|(id, _)| *id).collect();
        let mut out = json!({ "checked": ids.len() });
        if args.repair && !broken.is_empty() {
            self.edit_in_steps(|steps, evaluator| broken.iter().try_for_each(|&id| repair(steps, evaluator, id)))?;
            let doc = self.session.lock().doc().clone();
            // Operands disappear when an object becomes a plain mesh.
            let ids: Vec<_> = ids.into_iter().filter(|&id| doc.get(id).is_some()).collect();
            reports = self.reports(&doc, &ids);
            out["repaired"] = json!(broken);
        }
        out["triangles"] = json!(reports.iter().map(|(_, r)| r.triangles).sum::<usize>());
        out["problems"] = reports.iter().filter(|(_, r)| !r.is_clean()).map(|(id, r)| describe(*id, r)).collect();
        Ok(ToolOutput::json(out))
    }

    fn reports(&mut self, doc: &Document, ids: &[ObjectId]) -> Vec<(ObjectId, Report)> {
        ids.iter().map(|&id| (id, check(&self.evaluator.object(doc, id).mesh))).collect()
    }
}

/// Shape keys go through the modifiers first and then through the repair, each in its own step.
fn repair(steps: &mut Session, evaluator: &mut Evaluator, id: ObjectId) -> Result<(), String> {
    // It can have been an operand of one that became a plain mesh.
    let Some(object) = steps.doc().get(id) else { return Ok(()) };
    let is_base_fine = matches!(&object.shape, Some(Shape::Mesh(mesh)) if check(mesh).is_clean());
    let needs_mesh = is_base_fine && !object.morphs().is_empty();
    let evaluated = evaluator.finished(steps.doc(), id);
    if needs_mesh {
        steps.edit(|doc| doc.make_editable(id, &evaluated))?;
    }
    steps.edit(|doc| doc.repair(id, &evaluated).map(drop))
}

/// Shapes that are part of the model, in all or only in the given objects.
fn shapes(doc: &Document, ids: Option<&[ObjectId]>) -> Result<Vec<ObjectId>, String> {
    let operands = doc.operands();
    let all = match ids {
        Some(ids) => {
            ids.iter().try_for_each(|&id| doc.require(id).map(drop))?;
            doc.top_level(ids).into_iter().flat_map(|id| doc.subtree(id)).collect()
        }
        None => doc.objects().iter().map(|o| o.id).collect::<Vec<_>>(),
    };
    let is_shape = |id: &ObjectId| doc.get(*id).is_some_and(|o| !o.is_group()) && !operands.contains_key(id);
    Ok(all.into_iter().filter(is_shape).collect())
}

/// Only names what is wrong, to keep the answer short.
fn describe(id: ObjectId, report: &Report) -> Value {
    let mut out = json!({ "id": id });
    for (name, count) in [
        ("holes", report.holes),
        ("flipped_faces", report.flipped_faces.len()),
        ("degenerate_faces", report.degenerate_faces.len()),
        ("edges_with_more_than_two_faces", report.crowded_edges.len()),
    ] {
        if count > 0 {
            out[name] = json!(count);
        }
    }
    out
}
