use super::{ToolOutput, Toolbox};
use polyonga_core::geometry::check::{Report, check};
use polyonga_core::{Document, ObjectId};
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
            let meshes: Vec<_> = broken.iter().map(|&id| (id, self.evaluator.object(&doc, id))).collect();
            self.edit(|doc| meshes.iter().try_for_each(|(id, mesh)| doc.repair(*id, mesh).map(drop)))?;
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
