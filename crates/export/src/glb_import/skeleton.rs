//! Skins of a file as skeletons. Skins that share bones become one.

use super::file::{File, Result, damaged};
use super::names::short;
use super::tree::Tree;
use crate::curve::{SHIFT_ERROR, TURN_ERROR};
use glam::{Mat4, Quat, Vec3};
use polyonga_core::geometry::Bounds;
use polyonga_core::geometry::rig::{Influences, Weights};
use polyonga_core::{Bone, Rig};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

const MAX_BONES: usize = 256;
/// Every skin belongs to at least one part.
const MOST_SKINS: usize = 5000;
/// Places of bones in all skins, and nodes that move them.
const MOST_PLACES: usize = 4_000_000;

pub struct Joint {
    pub node: usize,
    /// Place in the list, always before this one.
    pub parent: Option<usize>,
    /// Place at rest in the space of the skeleton, which is in meters.
    pub rest: Mat4,
    back: Mat4,
}

/// How the points of a skin get into the space of the skeleton.
struct Skin {
    change: Mat4,
    /// Place of its joints in the list of the skeleton.
    joints: Vec<u16>,
}

#[derive(Default)]
pub struct Skeleton {
    pub name: String,
    pub joints: Vec<Joint>,
    /// Leads to the world.
    pub place: Mat4,
    skins: HashMap<usize, Skin>,
    /// The joints and all nodes above them, parents first.
    pub chain: Vec<usize>,
}

impl Skeleton {
    /// Skeletons for some of the skins.
    pub fn find(file: &File, tree: &Tree, skins: &BTreeSet<usize>) -> Result<Vec<Self>> {
        if skins.len() > MOST_SKINS {
            return Err(format!("the model has more than {MOST_SKINS} parts"));
        }
        let mut all = HashSet::new();
        let mut places = 0_usize;
        for &skin in skins {
            let skin = file.parts.skins.get(skin).ok_or_else(|| damaged("a skin is missing"))?;
            if skin.joints.is_empty() || skin.joints.iter().any(|&j| j >= tree.parents.len()) {
                return Err(damaged("a bone is missing"));
            }
            all.extend(skin.joints.iter().copied());
            places = places.saturating_add(skin.inverse_bind_matrices.map_or(Ok(0), |i| file.count(i))?);
        }
        if places > MOST_PLACES {
            return Err("the model is too large".into());
        }
        // The topmost joint of every node, parents first.
        let mut tops: Vec<Option<usize>> = vec![None; tree.order.len()];
        for &node in &tree.order {
            let above = tree.parents[node].and_then(|p| tops[p]);
            tops[node] = above.or_else(|| all.contains(&node).then_some(node));
        }
        let top = |joint: usize| tops[joint].unwrap_or(joint);
        let mut groups: Vec<(HashSet<usize>, Vec<usize>)> = Vec::new();
        for &skin in skins {
            let mut own: (HashSet<usize>, Vec<usize>) =
                (file.parts.skins[skin].joints.iter().map(|&j| top(j)).collect(), Vec::new());
            let (same, others) = groups.into_iter().partition(|g: &(HashSet<usize>, _)| !g.0.is_disjoint(&own.0));
            groups = others;
            for (tops, members) in same {
                own.0.extend(tops);
                own.1.extend(members);
            }
            own.1.push(skin);
            groups.push(own);
        }
        let mut out = Vec::new();
        for (_, skins) in &groups {
            let skeleton = Self::new(file, tree, skins)?;
            places += skeleton.chain.len();
            if places > MOST_PLACES {
                return Err("the model is too large".into());
            }
            out.push(skeleton);
        }
        Ok(out)
    }

    fn new(file: &File, tree: &Tree, skins: &[usize]) -> Result<Self> {
        let used: HashSet<usize> = skins.iter().flat_map(|&s| &file.parts.skins[s].joints).copied().collect();
        if used.len() > MAX_BONES {
            return Err(format!("a skeleton needs 1 to {MAX_BONES} bones"));
        }
        let sorted = |nodes: HashSet<usize>| {
            let mut nodes: Vec<usize> = nodes.into_iter().collect();
            nodes.sort_unstable_by_key(|&n| tree.rank[n]);
            nodes
        };
        let nodes = sorted(used);
        let index: HashMap<usize, usize> = nodes.iter().enumerate().map(|(i, &n)| (n, i)).collect();
        let mut rests: Vec<Option<Mat4>> = vec![None; nodes.len()];
        let mut place = None;
        let mut out = HashMap::new();
        for &number in skins {
            let skin = &file.parts.skins[number];
            let backs = match skin.inverse_bind_matrices {
                Some(i) => file.matrices(i)?,
                None => vec![Mat4::IDENTITY; skin.joints.len()],
            };
            if backs.len() < skin.joints.len() || backs.iter().any(|b| !is_sound(*b)) {
                return Err(damaged("a bone has no place"));
            }
            let joints: Vec<usize> = skin.joints.iter().map(|j| index[j]).collect();
            // Joints of skins before this one tell where its points belong.
            let shared = joints.iter().zip(&backs).find_map(|(&j, &back)| Some(rests[j]? * back));
            let change = match shared {
                Some(change) => change,
                None => {
                    let first = (0..joints.len()).min_by_key(|&i| joints[i]).unwrap_or(0);
                    let world = tree.places[skin.joints[first]] * backs[first];
                    let place = *place.get_or_insert_with(|| upright(world));
                    place.inverse() * world
                }
            };
            if !is_sound(change) {
                return Err(damaged("a bone has no place"));
            }
            for (&j, back) in joints.iter().zip(&backs) {
                rests[j].get_or_insert_with(|| change * back.inverse());
            }
            out.insert(number, Skin { change, joints: joints.iter().map(|&j| j as u16).collect() });
        }
        let joint = |(i, &node): (usize, &usize)| {
            let parent = tree.line(node).skip(1).find_map(|n| index.get(&n).copied());
            let rest = rests[i].unwrap_or_default();
            Joint { node, parent, rest, back: rest.inverse() }
        };
        let joints: Vec<Joint> = nodes.iter().enumerate().map(joint).collect();
        let named = skins.iter().map(|&s| &file.parts.skins[s].name).find(|n| !n.trim().is_empty());
        let above = tree.parents[nodes[0]].map(|p| &file.parts.nodes[p].name).filter(|n| !n.trim().is_empty());
        let name = named.or(above).map_or("model", |n| short(n)).to_owned();
        let above: HashSet<usize> = nodes.iter().flat_map(|&n| tree.line(n)).collect();
        Ok(Self { name, joints, place: place.unwrap_or_default(), skins: out, chain: sorted(above) })
    }

    /// How the points of a skin get into the space of the skeleton.
    pub fn change(&self, skin: usize) -> Mat4 {
        self.skins.get(&skin).map_or(Mat4::IDENTITY, |s| s.change)
    }

    pub fn skins(&self) -> impl Iterator<Item = usize> {
        self.skins.keys().copied()
    }

    pub fn weights(&self, skin: usize, bones: &[Influences]) -> Result<Weights> {
        let joints = self.skins.get(&skin).map_or(&[][..], |s| &s.joints);
        let one = |bones: &Influences| {
            let mut out = *bones;
            for (bone, share) in &mut out {
                let known = joints.get(usize::from(*bone)).copied();
                *bone = if *share > 0.0 { known.ok_or_else(|| damaged("a bone is missing"))? } else { 0 };
            }
            Ok(out)
        };
        Ok(Weights(bones.iter().map(one).collect::<Result<_>>()?))
    }

    /// How the bones are turned and moved away from their rest while the nodes are at some
    /// places, and whether any of them has another size.
    pub fn pose(&self, place: impl Fn(usize) -> Mat4) -> (Vec<(Quat, Vec3)>, bool) {
        let world = self.place.inverse();
        let moves: Vec<Mat4> = self.joints.iter().map(|j| world * place(j.node) * j.back).collect();
        let mut has_sizes = false;
        let own = |(i, joint): (usize, &Joint)| {
            let own = joint.parent.map_or(moves[i], |p| moves[p].inverse() * moves[i]);
            if !is_sound(own) {
                has_sizes = true;
                return (Quat::IDENTITY, Vec3::ZERO);
            }
            let (size, turn, _) = own.to_scale_rotation_translation();
            has_sizes |= (size - Vec3::ONE).abs().max_element() > 0.01;
            let turn = turn.normalize();
            let head = joint.rest.w_axis.truncate();
            let shift = own.transform_point3(head) - head;
            let is_turned = turn.xyz().length() * 2.0 > TURN_ERROR;
            let is_moved = shift.length() > SHIFT_ERROR;
            (if is_turned { turn } else { Quat::IDENTITY }, if is_moved { shift } else { Vec3::ZERO })
        };
        let pose = self.joints.iter().enumerate().map(own).collect();
        (pose, has_sizes)
    }

    pub fn rig(&self, file: &File) -> Result<Rig> {
        let extras = |i: usize| &file.parts.nodes[self.joints[i].node].extras;
        let tails = self.tails(|i| vector(&extras(i)["tail"]));
        let bone = |(i, tail): (usize, Vec3)| {
            let Joint { node, parent, rest, .. } = &self.joints[i];
            let bend = vector(&extras(i)["bend"]).and_then(|b| rest.transform_vector3(b).try_normalize());
            Bone {
                id: i as u16,
                name: short(&file.parts.nodes[*node].name).to_owned(),
                parent: parent.map(|p| p as u16),
                head: rest.w_axis.truncate(),
                tail,
                bend,
                turn: Quat::IDENTITY,
                shift: Vec3::ZERO,
            }
        };
        Rig::given(tails.into_iter().enumerate().map(bone).collect())
    }

    /// Files only know where bones begin. They point to the bone below them that carries
    /// the most, and the last ones go on like the bone before.
    fn tails(&self, known: impl Fn(usize) -> Option<Vec3>) -> Vec<Vec3> {
        let heads: Vec<Vec3> = self.joints.iter().map(|j| j.rest.w_axis.truncate()).collect();
        let reach = Bounds::from_points(heads.iter().copied()).size().max_element();
        let shortest = reach * 5e-3;
        let mut below = vec![1; heads.len()];
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); heads.len()];
        for i in (0..heads.len()).rev() {
            if let Some(parent) = self.joints[i].parent {
                below[parent] += below[i];
                children[parent].push(i);
            }
        }
        let mut tails: Vec<Vec3> = Vec::with_capacity(heads.len());
        for (i, &head) in heads.iter().enumerate() {
            let most = children[i].iter().map(|&c| below[c]).max().unwrap_or(0);
            let next: Vec<Vec3> = children[i].iter().filter(|&&c| below[c] == most).map(|&c| heads[c]).collect();
            let given = known(i).map(|tail| self.joints[i].rest.transform_point3(tail));
            let middle = (!next.is_empty()).then(|| next.iter().sum::<Vec3>() / next.len() as f32);
            let is_long = |tail: &Vec3| tail.is_finite() && tail.distance(head) > shortest.max(1e-6);
            let onward = || {
                let way = self.joints[i].parent.map_or(Vec3::ZERO, |p| tails[p] - heads[p]);
                let length = if way == Vec3::ZERO { reach.max(0.1) * 0.5 } else { way.length() * 0.5 };
                head + way.try_normalize().unwrap_or(Vec3::Y) * length.max(shortest * 2.0)
            };
            tails.push(given.filter(is_long).or(middle.filter(is_long)).unwrap_or_else(onward));
        }
        tails
    }
}

/// Can be undone.
fn is_sound(matrix: Mat4) -> bool {
    matrix.is_finite() && matrix.determinant().abs() > 1e-30 && matrix.inverse().is_finite()
}

/// The place and the rotation of a matrix, without its size.
fn upright(matrix: Mat4) -> Mat4 {
    let (_, turn, place) = matrix.to_scale_rotation_translation();
    let turn = if turn.is_finite() { turn.normalize() } else { Quat::IDENTITY };
    Mat4::from_rotation_translation(turn, place)
}

fn vector(value: &Value) -> Option<Vec3> {
    let number = |i: usize| value[i].as_f64().map(|n| n as f32).filter(|n| n.is_finite());
    Some(Vec3::new(number(0)?, number(1)?, number(2)?))
}
