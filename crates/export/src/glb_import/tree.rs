//! The nodes of a file and where they are.

use super::file::{File, Result, damaged};
use super::format::Node;
use glam::{Mat4, Quat, Vec3};
use polyonga_core::Transform;

/// Nodes inside of nodes.
const MOST_LEVELS: usize = 1000;

pub struct Tree {
    pub parents: Vec<Option<usize>>,
    /// All nodes, parents before their children.
    pub order: Vec<usize>,
    /// Place of every node in this order.
    pub rank: Vec<usize>,
    /// Places in the world.
    pub places: Vec<Mat4>,
    /// Nodes of the scene that is shown.
    pub is_shown: Vec<bool>,
}

impl Tree {
    pub fn new(file: &File) -> Result<Self> {
        let nodes = &file.parts.nodes;
        let mut parents = vec![None; nodes.len()];
        for (i, node) in nodes.iter().enumerate() {
            for &child in &node.children {
                let parent = parents.get_mut(child).ok_or_else(|| damaged("a node is missing"))?;
                if parent.replace(i).is_some() {
                    return Err(damaged("a node has two parents"));
                }
            }
        }
        let mut order: Vec<usize> = (0..nodes.len()).filter(|&i| parents[i].is_none()).collect();
        let mut next = 0;
        while let Some(&i) = order.get(next) {
            order.extend(&nodes[i].children);
            next += 1;
        }
        // Nodes in a ring are never reached.
        if order.len() != nodes.len() {
            return Err(damaged("a node is its own parent"));
        }
        let (mut rank, mut levels) = (vec![0; nodes.len()], vec![0; nodes.len()]);
        for (i, &node) in order.iter().enumerate() {
            rank[node] = i;
            levels[node] = parents[node].map_or(0, |p| levels[p] + 1);
        }
        // Everything asks for what is above a node.
        if levels.iter().any(|&l| l >= MOST_LEVELS) {
            return Err("there are too many groups inside of each other".into());
        }
        let mut is_shown = vec![file.parts.scenes.is_empty(); nodes.len()];
        for &root in file.parts.scenes.get(file.parts.scene).into_iter().flat_map(|s| &s.nodes) {
            *is_shown.get_mut(root).ok_or_else(|| damaged("a node is missing"))? = true;
        }
        let mut places = vec![Mat4::IDENTITY; nodes.len()];
        for &i in &order {
            places[i] = Pose::of(&nodes[i]).matrix();
            if let Some(parent) = parents[i] {
                places[i] = places[parent] * places[i];
                is_shown[i] |= is_shown[parent];
            }
            if !places[i].is_finite() {
                return Err(damaged("a number is too large"));
            }
        }
        Ok(Self { parents, order, rank, places, is_shown })
    }

    /// The node and those above it, from the bottom to the top.
    pub fn line(&self, node: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(node), |&i| self.parents[i])
    }
}

/// Place of a node in its parent.
#[derive(Clone, Copy)]
pub struct Pose {
    pub shift: Vec3,
    pub turn: Quat,
    pub size: Vec3,
    /// Used instead of the others when there is one.
    whole: Option<Mat4>,
}

impl Pose {
    pub fn of(node: &Node) -> Self {
        let turn = node.rotation.map_or(Quat::IDENTITY, Quat::from_array);
        Self {
            shift: node.translation.map_or(Vec3::ZERO, Vec3::from),
            turn: if turn.length_squared() > 1e-12 { turn.normalize() } else { Quat::IDENTITY },
            size: node.scale.map_or(Vec3::ONE, Vec3::from),
            whole: node.matrix.as_ref().map(Mat4::from_cols_array),
        }
    }

    pub fn matrix(&self) -> Mat4 {
        self.whole.unwrap_or_else(|| Mat4::from_scale_rotation_translation(self.size, self.turn, self.shift))
    }
}

/// Place of an object, and a change of its points when no object can have this place.
/// `None` when nothing of it could be seen.
pub fn split(place: Mat4) -> Option<(Transform, Mat4)> {
    let sides = [place.x_axis, place.y_axis, place.z_axis];
    if sides.iter().any(|s| s.length() < 1e-6) {
        return None;
    }
    let transform = Transform::from_matrix(place);
    if transform.is_usable() {
        let again = transform.matrix();
        let is_same = |(a, b): (&glam::Vec4, glam::Vec4)| a.distance(b) < 1e-3 * a.length();
        if sides.iter().zip([again.x_axis, again.y_axis, again.z_axis]).all(is_same) {
            return Some((transform, Mat4::IDENTITY));
        }
    }
    Some((Transform::default(), place))
}
