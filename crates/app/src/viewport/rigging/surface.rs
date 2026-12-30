//! Finds places inside of the model, and the bones behind its surface.

use crate::editor::Editor;
use glam::Vec3;
use polyonga_core::{BoneId, Instance, ObjectId, Rig, Session};
use polyonga_render::Ray;
use polyonga_render::pick::pick_instance;
use std::collections::HashMap;

/// A ray crosses the surface of one object at most this often.
const CROSSINGS: usize = 32;

/// The place on a ray in the middle between front and back of what is there. When there are
/// several things behind each other, the one next to `near`.
pub fn middle(ray: &Ray, near: Vec3, root: ObjectId, ed: &mut Editor, session: &Session) -> Option<Vec3> {
    let ids = session.doc().subtree(root);
    let parts = ed.scene(session).iter().filter(|i| !i.is_operand && ids.contains(&i.id));
    let wanted = (near - ray.origin).dot(ray.dir);
    let middles = parts.flat_map(|part| spans(ray, part)).map(|(from, to)| (from + to) * 0.5);
    let distance = middles.min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()))?;
    Some(ray.origin + ray.dir * distance)
}

/// Distances where the ray enters and leaves an object.
fn spans(ray: &Ray, part: &Instance) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let (mut start, mut depth, mut entered) = (0.0, 0, 0.0);
    for _ in 0..CROSSINGS {
        let rest = Ray { origin: ray.origin + ray.dir * start, dir: ray.dir };
        let Some(hit) = pick_instance(&rest, part) else { break };
        let at = start + hit.distance;
        if hit.normal.dot(ray.dir) < 0.0 {
            if depth == 0 {
                entered = at;
            }
            depth += 1;
        } else if depth > 0 {
            depth -= 1;
            if depth == 0 {
                out.push((entered, at));
            }
        }
        start = at + (at.abs() * 1e-5).max(1e-5);
    }
    out
}

/// The bone that moves a place of the surface the most.
pub fn bone_of(id: ObjectId, face: usize, rig: &Rig, ed: &mut Editor, session: &Session) -> Option<BoneId> {
    let weights = ed.evaluator.weights(session.doc(), id)?;
    let mesh = ed.evaluator.object(session.doc(), id);
    let mut shares: HashMap<u16, f32> = HashMap::new();
    for &v in &mesh.mesh.faces.get(face)?.verts {
        weights.0[v as usize].iter().for_each(|&(bone, share)| *shares.entry(bone).or_default() += share);
    }
    let most = shares.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    rig.bones().get(usize::from(most.0)).map(|b| b.id)
}
