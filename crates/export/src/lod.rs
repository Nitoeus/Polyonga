//! Versions of a model with fewer triangles, for a look from far away.

use crate::model::{Hold, Key, Model, Part};
use glam::Vec3;
use polyonga_core::geometry::decimate::{Reduced, reduce};
use polyonga_core::geometry::follow::follow_merged;
use polyonga_core::geometry::rig::carry_merged;
use polyonga_core::geometry::{Face, Mesh, Normals, Shading};
use polyonga_core::{Evaluated, ObjectId};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What a face belongs to: its part, its color and its piece of the picture.
type Kind = (usize, u16, u32);

/// Every version has half of the triangles of the one before. All parts are reduced
/// together, so that the ones that matter least give up most.
pub fn levels(model: &Model, count: u32) -> Vec<Model> {
    if count == 0 {
        return Vec::new();
    }
    let mut all = Mesh::default();
    let mut kinds = Vec::new();
    let mut names: Vec<Kind> = Vec::new();
    let mut known: HashMap<Kind, u32> = HashMap::new();
    let mut cuts: HashSet<(u32, u32)> = HashSet::new();
    for (i, part) in model.parts.values().enumerate() {
        let shape = &part.mesh;
        let base = all.positions.len() as u32;
        if let Some(uvs) = &shape.uvs {
            cuts.extend(uvs.cuts(&shape.mesh).iter().map(|(a, b)| (a + base, b + base)));
        }
        for (face, &swatch) in shape.swatches.iter().enumerate() {
            let kind = (i, swatch, shape.uvs.as_ref().map_or(0, |u| u.piece_of[face]));
            kinds.push(*known.entry(kind).or_insert_with(|| {
                names.push(kind);
                names.len() as u32 - 1
            }));
        }
        let mut mesh = shape.mesh.clone();
        mesh.transform(part.world);
        all.append(&mesh);
    }
    let ratios: Vec<f32> = (1..=count as i32).map(|i| 0.5_f32.powi(i)).collect();
    let steps = reduce(&all, &kinds, |edge| cuts.contains(&edge), &ratios);
    steps.into_iter().map(|step| divide(model, step, &names)).collect()
}

/// Gives every part its faces back.
fn divide(model: &Model, step: Reduced, names: &[Kind]) -> Model {
    let mut meshes: Vec<(Mesh, Vec<Kind>)> = model.parts.values().map(|_| Default::default()).collect();
    let mut places: Vec<Option<u32>> = vec![None; step.mesh.positions.len()];
    let mut owners = vec![0; step.mesh.positions.len()];
    for (face, &kind) in step.mesh.faces.iter().zip(&step.kinds) {
        let kind = names[kind as usize];
        let (mesh, kinds) = &mut meshes[kind.0];
        let own = |&v: &u32| {
            owners[v as usize] = kind.0;
            *places[v as usize].get_or_insert_with(|| mesh.push_vertex(step.mesh.positions[v as usize]))
        };
        let verts: Vec<u32> = face.verts.iter().map(own).collect();
        mesh.faces.push(Face::new(verts, 0));
        kinds.push(kind);
    }
    for &(a, b) in &step.mesh.sharp {
        if let (Some(x), Some(y)) = (places[a as usize], places[b as usize]) {
            meshes[owners[a as usize]].0.sharp.insert((x.min(y), x.max(y)));
        }
    }
    // The points of all parts follow each other.
    let place = |&v: &u32| places.get(v as usize).copied().flatten().unwrap_or(u32::MAX);
    let mut into = step.into.iter().map(place);
    let one = |((&id, part), (mesh, kinds)): ((&ObjectId, &Part), (Mesh, Vec<Kind>))| {
        let into: Vec<u32> = into.by_ref().take(part.mesh.mesh.positions.len()).collect();
        (!mesh.faces.is_empty()).then(|| (id, simpler(part, mesh, &kinds, &into)))
    };
    Model { parts: model.parts.iter().zip(meshes).filter_map(one).collect() }
}

/// The part with another mesh, which is still in the project instead of in the part. `into`
/// tells which point of it every old one is a part of.
fn simpler(part: &Part, mut mesh: Mesh, kinds: &[Kind], into: &[u32]) -> Part {
    mesh.transform(part.world.inverse());
    let old = &part.mesh;
    let normals = old.normals.as_ref().map(|n| Normals::smooth(&mesh, n.angle()));
    let uvs = old.uvs.as_ref().map(|u| u.carry(&old.mesh, &mesh, kinds.iter().map(|k| k.2).collect()));
    let hold = part.hold.as_ref().map(|h| {
        let weights = carry_merged(&old.mesh, &h.weights, &mesh, into);
        Hold { root: h.root, weights: Arc::new(weights) }
    });
    let lists: Vec<&[Vec3]> = part.keys.iter().map(|k| &k.moves[..]).collect();
    let moved = if lists.is_empty() { Vec::new() } else { follow_merged(&old.mesh, &lists, &mesh, into) };
    let shading = old.normals.as_ref().map(|n| Shading::new(&mesh, n.angle()));
    let mut out = Evaluated::finished(mesh, kinds.iter().map(|k| k.1).collect(), normals);
    out.uvs = uvs;
    let mesh = Arc::new(out);
    let key = |(key, moves): (&Key, Vec<Vec3>)| {
        let whole = Arc::new(mesh.moved(&moves, shading.as_ref()));
        Key { moves, whole, ..key.clone() }
    };
    let keys = part.keys.iter().zip(moved).map(key).collect();
    Part { mesh, keys, hold, ..part.clone() }
}
