//! Painting how much the bones move a model.

use super::rig::find;
use super::schema::{ToolDef, about, flag, id, ids, list, number, object, one_of, range, text, vec3};
use super::{ToolOutput, Toolbox};
use glam::Vec3;
use polyonga_core::geometry::Uvs;
use polyonga_core::geometry::rig::WeightTool;
use polyonga_core::rig::{RigPainter, WeightStroke};
use polyonga_core::{Document, Evaluator, Instance, ObjectId};
use polyonga_render::weights;
use serde::Deserialize;
use serde_json::{Value, json};

/// Every point of a stroke has to look for the surface.
const MAX_POINTS: usize = 400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaintWeights {
    id: ObjectId,
    /// Objects whose painted weights are forgotten before the strokes.
    #[serde(default)]
    reset: Vec<ObjectId>,
    #[serde(default)]
    strokes: Vec<Stroke>,
    /// Bone whose weights are shown in a picture.
    show: Option<String>,
    yaw: Option<f32>,
    pitch: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stroke {
    bone: String,
    #[serde(default)]
    tool: WeightTool,
    points: Vec<Vec3>,
    radius: f32,
    strength: Option<f32>,
    softness: Option<f32>,
    both_sides: Option<bool>,
}

pub(super) fn definition() -> ToolDef {
    let stroke = json!({
        "bone": text(),
        "tool": one_of(&["add", "subtract", "smooth"]),
        "points": list(vec3()),
        "radius": number(),
        "strength": range(0, 1),
        "softness": range(0, 1),
        "both_sides": flag(),
    });
    ToolDef::edits(
        "paint_weights",
        "Paints how much each bone moves the surface, where a joint bends badly.",
        object(
            json!({
                "id": id(),
                "reset": about(ids(), "Objects that get automatic weights again."),
                "strokes": about(
                    list(object(stroke, &["bone", "points", "radius"])),
                    "{\"bone\":\"head\",\"tool\":\"add, subtract or smooth\",\"points\":[[x,y,z]],\"radius\":0.1}. Also strength, softness, both_sides.",
                ),
                "show": about(text(), "Bone whose weights to picture."),
                "yaw": number(),
                "pitch": range(-90, 90),
            }),
            &["id"],
        ),
    )
    .more(&["show", "reset", "yaw", "pitch"])
}

/// Average share of every bone that moves an object.
pub(super) fn describe(doc: &Document, evaluator: &mut Evaluator, id: ObjectId) -> Value {
    let Some((weights, (_, rig))) = evaluator.weights(doc, id).zip(doc.rig_of(id)) else { return Value::Null };
    let mut sums = vec![0.0_f32; rig.bones().len()];
    weights.0.iter().flatten().for_each(|&(bone, share)| sums[usize::from(bone)] += share);
    let count = weights.0.len().max(1) as f32;
    let used = rig.bones().iter().zip(sums).map(|(bone, sum)| (bone, (sum / count * 1000.0).round() / 1000.0));
    used.filter(|u| u.1 > 0.0)
        .map(|(bone, share)| (bone.name.clone(), json!(share)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

impl Toolbox {
    pub(super) fn paint_weights(&mut self, args: PaintWeights) -> Result<ToolOutput, String> {
        if args.strokes.is_empty() && args.reset.is_empty() && args.show.is_none() {
            return Err("give strokes, objects to reset, or a bone to show".into());
        }
        if args.strokes.iter().map(|s| s.points.len()).sum::<usize>() > MAX_POINTS {
            return Err(format!("one call can use up to {MAX_POINTS} points"));
        }
        let mut evaluator = std::mem::take(&mut self.evaluator);
        let result = match args.strokes.is_empty() && args.reset.is_empty() {
            true => Ok(Vec::new()),
            false => self.edit(|doc| paint(doc, args.id, &args.reset, args.strokes, &mut evaluator)),
        };
        self.evaluator = evaluator;
        let painted = result?;
        let doc = self.session.lock().doc().clone();
        let objects: Vec<_> = painted
            .into_iter()
            .map(|id| json!({ "id": id, "weights": describe(&doc, &mut self.evaluator, id) }))
            .collect();
        let mut out = ToolOutput::json(json!({ "painted": objects }));
        if let Some(bone) = args.show {
            out.png = Some(self.show_weights(&doc, args.id, &bone, args.yaw, args.pitch)?);
        }
        Ok(out)
    }

    /// The model with the weights of one bone as colors.
    fn show_weights(
        &mut self,
        doc: &Document,
        id: ObjectId,
        bone: &str,
        yaw: Option<f32>,
        pitch: Option<f32>,
    ) -> Result<Vec<u8>, String> {
        let (root, rig) = doc.rig_of(id).ok_or("this object has no skeleton")?;
        let bone = rig.index(find(rig, bone)?).ok_or("this bone does not exist")? as u16;
        let (palette, swatch) = weights::palette(&doc.palette);
        let mut instances: Vec<Instance> = self.visible(doc, Some(&[root]))?;
        for instance in &mut instances {
            let Some(own) = self.evaluator.weights(doc, instance.id) else { continue };
            let uvs = Uvs::by_vertex(&instance.mesh.mesh, |v| weights::place(own.share(v as usize, bone)));
            (instance.mesh, instance.cover) = (weights::colored(&instance.mesh, swatch, uvs), Some(weights::cover()));
        }
        self.preview(&instances, None, &palette, yaw, pitch, Default::default())
    }
}

/// Returns the objects that were painted.
fn paint(
    doc: &mut Document,
    id: ObjectId,
    reset: &[ObjectId],
    strokes: Vec<Stroke>,
    evaluator: &mut Evaluator,
) -> Result<Vec<ObjectId>, String> {
    let root = doc.rig_of(id).ok_or("this object has no skeleton; fit a template first")?.0;
    if reset.iter().any(|&id| doc.rig_of(id).map(|r| r.0) != Some(root)) {
        return Err("only parts of the model can follow its bones".into());
    }
    reset.iter().try_for_each(|&id| doc.forget_weights(id))?;
    if strokes.is_empty() {
        return Ok(Vec::new());
    }
    let (space, rig) = (doc.rig_space(root), doc.rig_of(root).ok_or("this object has no skeleton")?.1.clone());
    let mut painter = RigPainter::new(doc, root, evaluator)?;
    let mut painted = Vec::new();
    for stroke in strokes {
        let points: Vec<_> = stroke.points.iter().map(|&p| space.from_world(p)).collect();
        let settings = WeightStroke {
            tool: stroke.tool,
            bone: find(&rig, &stroke.bone)?,
            radius: stroke.radius,
            strength: stroke.strength.unwrap_or(0.5),
            softness: stroke.softness.unwrap_or(0.6),
            both_sides: stroke.both_sides.unwrap_or(true),
        };
        painter.line(&rig, space.unit, &settings, &points)?;
        painted.extend(painter.finish());
    }
    painted.sort_unstable();
    painted.dedup();
    painter.store(doc, &painted)?;
    Ok(painted)
}
