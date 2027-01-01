//! Skeletons that no surface is tied to: those of files with nothing but movements, and those
//! whose bones carry whole shapes. They become skins as well, because only these are read.

use super::Reader;
use crate::glb_import::format::{MeshPart, Node, Primitive, Skin};
use glam::{DMat4, DQuat, DVec3, Vec3};
use std::collections::{BTreeMap, HashSet};

const BONES: &str = "the file has only a skeleton, so its bones became simple shapes";

/// A skeleton cannot have more.
const MOST_BONES: usize = 256;
/// Bones and the ways between them that get a shape.
const MOST_SHAPES: usize = 2000;
/// Corners of a shape for a bone that points up with a length of one.
const MIDDLE: f64 = 0.2;
const WIDTH: f64 = 0.08;

/// The bones below one that stands in no other.
#[derive(Default)]
struct Group {
    nodes: Vec<usize>,
    /// Ends of the last bones: the bone and a place.
    tails: Vec<(usize, DVec3)>,
    /// Whether whole shapes stand on the bones.
    has_shapes: bool,
    is_used: bool,
}

/// Kinds of objects that are bones.
pub fn is_bone(detail: &str) -> bool {
    matches!(detail, "LimbNode" | "Limb" | "Root")
}

/// Whether a bone only tells where the one above it ends.
pub fn is_end(node: &Node) -> bool {
    let name = node.name.to_lowercase();
    node.children.is_empty() && node.mesh.is_none() && (name.ends_with("_end") || name.ends_with("nub"))
}

fn local(node: &Node) -> DMat4 {
    let vector = |v: Option<[f32; 3]>, usual: Vec3| v.map_or(usual, Vec3::from).as_dvec3();
    let turn = node.rotation.map_or(DQuat::IDENTITY, |r| DQuat::from_array(r.map(f64::from)));
    let (size, shift) = (vector(node.scale, Vec3::ONE), vector(node.translation, Vec3::ZERO));
    DMat4::from_scale_rotation_translation(size, turn, shift)
}

impl Reader<'_> {
    /// Gives skeletons without a surface a skin.
    pub(super) fn loose_bones(&mut self) {
        let (groups, places) = self.groups();
        let is_bare = self.parts.gltf.nodes.iter().all(|n| n.mesh.is_none());
        for group in groups.into_iter().filter(|g| !g.is_used && (g.has_shapes || is_bare)) {
            let is_sound = |&n: &usize| places[n].is_finite() && places[n].determinant().abs() > 1e-20;
            // With too many bones the shapes stay where they are, and the others are told why.
            if !group.nodes.iter().all(is_sound) || group.has_shapes && group.nodes.len() > MOST_BONES {
                continue;
            }
            let primitives = if group.has_shapes { Vec::new() } else { self.figure(&group, &places) };
            self.notes.add_if(!primitives.is_empty(), BONES);
            let backs: Vec<_> = group.nodes.iter().map(|&n| places[n].inverse().as_mat4().to_cols_array()).collect();
            let inverse_bind_matrices = Some(self.parts.reals(backs));
            let gltf = &mut self.parts.gltf;
            gltf.skins.push(Skin { name: String::new(), joints: group.nodes, inverse_bind_matrices });
            gltf.meshes.push(MeshPart { primitives, ..MeshPart::default() });
            let (mesh, skin) = (Some(gltf.meshes.len() - 1), Some(gltf.skins.len() - 1));
            gltf.nodes.push(Node { name: self.name.to_owned(), mesh, skin, ..Node::default() });
            let node = gltf.nodes.len() - 1;
            gltf.scenes.iter_mut().for_each(|s| s.nodes.push(node));
        }
    }

    /// All skeletons, and the places of all nodes in the world.
    fn groups(&self) -> (Vec<Group>, Vec<DMat4>) {
        let gltf = &self.parts.gltf;
        let used: HashSet<usize> = gltf.skins.iter().flat_map(|s| s.joints.iter().copied()).collect();
        let mut places = vec![DMat4::IDENTITY; gltf.nodes.len()];
        let mut groups: Vec<Group> = Vec::new();
        // Nodes with the one above them and their skeleton.
        let roots = gltf.scenes.iter().flat_map(|s| &s.nodes);
        let mut open: Vec<(usize, Option<usize>, Option<usize>)> = roots.map(|&n| (n, None, None)).collect();
        open.reverse();
        while let Some((node, parent, mut group)) = open.pop() {
            let part = &gltf.nodes[node];
            places[node] = parent.map_or(DMat4::IDENTITY, |p| places[p]) * local(part);
            if is_bone(self.models[node].object.detail) {
                let own = *group.get_or_insert_with(|| {
                    groups.push(Group::default());
                    groups.len() - 1
                });
                let own = &mut groups[own];
                match parent.filter(|_| is_end(part) && !own.nodes.is_empty()) {
                    Some(parent) => own.tails.push((parent, places[node].w_axis.truncate())),
                    None => own.nodes.push(node),
                }
            }
            if let Some(group) = group.map(|g| &mut groups[g]) {
                group.has_shapes |= part.mesh.is_some() && part.skin.is_none();
                group.is_used |= used.contains(&node);
            }
            open.extend(part.children.iter().rev().map(|&c| (c, Some(node), group)));
        }
        (groups, places)
    }

    /// A shape for every bone that leads to the next ones, in the world.
    fn figure(&mut self, group: &Group, places: &[DMat4]) -> Vec<Primitive> {
        let head = |node: usize| places[node].w_axis.truncate();
        let number: BTreeMap<usize, usize> = group.nodes.iter().enumerate().map(|(i, &n)| (n, i)).collect();
        // The closest bone above, which can have other objects in between.
        let above = |node: usize| self.line(node).skip(1).find_map(|n| number.get(&n).copied());
        let parents: Vec<Option<usize>> = group.nodes.iter().map(|&n| above(n)).collect();
        let heads = group.nodes.iter().map(|&n| head(n));
        let mut ways: Vec<(usize, DVec3)> = parents.iter().zip(heads).filter_map(|(p, at)| Some(((*p)?, at))).collect();
        ways.extend(group.tails.iter().filter_map(|t| Some((*number.get(&t.0)?, t.1))));
        let leads: HashSet<usize> = ways.iter().map(|w| w.0).collect();
        for (i, parent) in parents.iter().enumerate().filter(|(i, _)| !leads.contains(i)) {
            // The last bones go on like the ones before them.
            let at = head(group.nodes[i]);
            let way = parent.map_or(DVec3::Y * 0.2, |p| at - head(group.nodes[p])) * 0.5;
            ways.push((i, at + way));
        }
        let (mut points, mut bones) = (Vec::new(), Vec::new());
        for (bone, end) in ways.into_iter().take(MOST_SHAPES) {
            let start = head(group.nodes[bone]);
            let way = end - start;
            if !way.is_finite() || way.length() < 1e-5 {
                continue;
            }
            let side = way.any_orthogonal_vector().normalize() * way.length() * WIDTH;
            let other = way.normalize().cross(side);
            let ring = [side, other, -side, -other].map(|s| start + way * MIDDLE + s);
            for i in 0..4 {
                let (one, next) = (ring[i], ring[(i + 1) % 4]);
                points.extend([start, next, one, one, next, end].map(|p| p.as_vec3().to_array()));
                bones.extend([[bone as u32, 0, 0, 0]; 6]);
            }
        }
        if points.is_empty() {
            return Vec::new();
        }
        let sides = vec![3; points.len() / 3];
        let shares = vec![[1.0, 0.0, 0.0, 0.0]; points.len()];
        let attributes = BTreeMap::from([
            ("POSITION".to_owned(), self.parts.reals(points)),
            ("JOINTS_0".to_owned(), self.parts.wholes(bones)),
            ("WEIGHTS_0".to_owned(), self.parts.reals(shares)),
        ]);
        vec![Primitive { attributes, sides, ..Primitive::default() }]
    }
}
