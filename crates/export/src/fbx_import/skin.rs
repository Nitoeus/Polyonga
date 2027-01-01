//! What ties the points of a surface to the bones.

use super::bones::{is_bone, is_end};
use super::mesh::Shares;
use super::record::Record;
use super::scene::Object;
use super::{Reader, Result, damaged};
use crate::glb_import::format::Skin;
use crate::glb_import::notes;
use glam::{DMat4, DVec3};
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// More could not be used, so bones that move nothing are left out then.
const MOST_BONES: usize = 256;

fn matrix(record: &Record, name: &str) -> Option<DMat4> {
    let all = record.reals(name).first_chunk::<16>()?;
    Some(DMat4::from_cols_array(all)).filter(|m| m.is_finite() && m.determinant().abs() > 1e-30)
}

/// Bones of a skin with the way from the surface to each of them, in the numbers of the file.
#[derive(Default)]
struct Bones {
    nodes: Vec<usize>,
    backs: Vec<DMat4>,
}

impl Bones {
    fn number(&mut self, node: usize, back: DMat4) -> u32 {
        let known = self.nodes.iter().position(|&n| n == node);
        known.unwrap_or_else(|| {
            self.nodes.push(node);
            self.backs.push(back);
            self.nodes.len() - 1
        }) as u32
    }
}

impl Reader<'_> {
    /// Collects where all bones were when surfaces were tied to them.
    pub(super) fn find_binds(&mut self) {
        for cluster in self.scene.order.iter().map(|id| self.scene.objects[id]).filter(|o| o.detail == "Cluster") {
            let bone = self.scene.below(cluster.id, "Model").next().and_then(|b| self.node_of.get(&b.id));
            if let Some((&bone, place)) = bone.zip(matrix(cluster.record, "TransformLink")) {
                self.binds.entry(bone).or_insert(place);
            }
        }
    }

    /// Place in the world at rest, in the numbers of the file.
    fn world(&self, node: usize) -> DMat4 {
        self.line(node).fold(DMat4::IDENTITY, |below, n| self.models[n].joint.rest().matrix() * below)
    }

    /// Number of the skin of a surface, and the bones of its points.
    pub(super) fn skin(&mut self, node: usize, geometry: Object, points: usize) -> Result<Option<(usize, Shares)>> {
        let (scene, inside) = (self.scene, self.models[node].inside);
        let deformers = || scene.below(geometry.id, "Deformer");
        self.notes.add_if(deformers().any(|d| d.detail == "VertexCacheDeformer"), notes::FORMS);
        let mut bones = Bones::default();
        let mut shares: Shares = vec![Vec::new(); points];
        // Where the surface was when it was tied, in the world.
        let mut world = None;
        let mut known = HashSet::new();
        self.count(scene.links_below(geometry.id).len())?;
        for skin in deformers().filter(|d| d.detail == "Skin") {
            self.count(scene.links_below(skin.id).len())?;
            for cluster in scene.below(skin.id, "Deformer") {
                self.count(1 + scene.links_below(cluster.id).len())?;
                let bone = scene.below(cluster.id, "Model").next().and_then(|b| self.node_of.get(&b.id).copied());
                let Some(bone) = bone.filter(|_| known.insert(cluster.id)) else { continue };
                let record = cluster.record;
                self.count(record.wholes("Indexes").len() + 16)?;
                // Leads from the surface to the bone, although its name sounds different.
                let link = matrix(record, "TransformLink");
                let guess = || link.unwrap_or_else(|| self.world(bone)).inverse() * self.world(node);
                let back = matrix(record, "Transform").unwrap_or_else(guess);
                if !back.is_finite() || back.determinant().abs() < 1e-30 {
                    return Err(damaged("a bone has no place"));
                }
                world = world.or_else(|| Some(link? * back));
                let number = bones.number(bone, back);
                if bones.nodes.len() > MOST_BONES {
                    return Err(format!("a skeleton needs 1 to {MOST_BONES} bones"));
                }
                for (&point, &share) in record.wholes("Indexes").iter().zip(record.reals("Weights")) {
                    let own = usize::try_from(point).ok().and_then(|p| shares.get_mut(p));
                    // Files that were changed by other programs can name points that are gone.
                    if let Some(own) = own.filter(|_| share > 0.0 && share.is_finite()) {
                        own.push((number, share as f32));
                    }
                }
            }
        }
        if bones.nodes.is_empty() {
            return Ok(None);
        }
        shares.iter_mut().for_each(|s| s.sort_by(|a, b| b.1.total_cmp(&a.1)));
        if let Some(world) = world {
            self.add_idle(&mut bones, world);
        }
        let backs = bones.nodes.iter().zip(&bones.backs).map(|(&node, back)| {
            let grow = |by: f64| DMat4::from_scale(DVec3::splat(by));
            (grow(self.models[node].inside) * *back * grow(1.0 / inside)).as_mat4().to_cols_array()
        });
        let backs: Vec<_> = backs.collect();
        let inverse_bind_matrices = Some(self.parts.reals(backs));
        self.parts.gltf.skins.push(Skin { name: String::new(), joints: bones.nodes, inverse_bind_matrices });
        Ok(Some((self.parts.gltf.skins.len() - 1, shares)))
    }

    /// Adds the bones around the others that move no points themselves, such as the root of a
    /// skeleton. `world` is the place of the surface when it was tied.
    fn add_idle(&mut self, bones: &mut Bones, world: DMat4) {
        let is_bone = |node: usize| is_bone(self.models[node].object.detail);
        let rest = |node: usize| self.models[node].joint.rest().matrix();
        // Places of the bones when the surface was tied.
        let mut places: HashMap<usize, DMat4> =
            bones.nodes.iter().zip(&bones.backs).map(|(&n, back)| (n, world * back.inverse())).collect();
        let mut new = Vec::new();
        for &node in &bones.nodes {
            for (below, node) in self.line(node).zip(self.line(node).skip(1)) {
                if !is_bone(node) || places.contains_key(&node) {
                    break;
                }
                // Another surface may tell it exactly.
                let guess = || places[&below] * rest(below).inverse();
                let place = self.binds.get(&node).copied().unwrap_or_else(guess);
                places.insert(node, place);
                new.push(node);
            }
        }
        let nodes = &self.parts.gltf.nodes;
        let mut open: Vec<usize> = bones.nodes.iter().chain(&new).copied().collect();
        let mut tails = Vec::new();
        while let Some(node) = open.pop() {
            for &child in nodes[node].children.iter().filter(|&&c| is_bone(c)) {
                if places.contains_key(&child) {
                    continue;
                }
                // Some programs only add these to tell where the last bones end.
                if is_end(&nodes[child]) {
                    tails.push((node, child));
                    continue;
                }
                let place = self.binds.get(&child).copied().unwrap_or_else(|| places[&node] * rest(child));
                places.insert(child, place);
                new.push(child);
                open.push(child);
            }
        }
        for (node, end) in tails {
            let tail = self.parts.gltf.nodes[end].translation;
            self.parts.gltf.nodes[node].extras = json!({ "tail": tail });
        }
        let is_sound = |m: &DMat4| m.is_finite() && m.determinant().abs() > 1e-30;
        if bones.nodes.len() + new.len() <= MOST_BONES && new.iter().all(|n| is_sound(&places[n])) {
            for node in new {
                bones.number(node, places[&node].inverse() * world);
            }
        }
    }
}
