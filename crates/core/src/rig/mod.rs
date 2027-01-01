//! Skeletons that move a model. Bones are stored at rest, in the space of the object that
//! holds them, together with how they are turned.

mod bind;
mod edit;
mod given;
mod hand;
mod in_document;
mod library;
mod painter;
mod pose;
mod shapes;

pub(crate) use bind::Bound;
pub use edit::End;
pub use hand::HandWeights;
pub use in_document::RigSpace;
pub use library::Pose;
pub use painter::{RigPainter, WeightStroke};
pub use pose::Pull;
pub(crate) use pose::mirrored;
pub(crate) use shapes::{FIRST_SHAPE, shape_key};
pub use shapes::{ShapeTrack, other_shape};

use crate::clip::Clip;
use glam::{Quat, Vec3};
use polyonga_geometry::rig::fit::Fitted;
use polyonga_geometry::rig::{Joint, Segment, movements};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

/// More bones than this are not useful for games.
const MAX_BONES: usize = 256;
/// Beginnings of the names of bones that come in pairs.
const SIDES: [&str; 2] = ["left_", "right_"];

pub type BoneId = u16;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bone {
    pub id: BoneId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<BoneId>,
    pub head: Vec3,
    pub tail: Vec3,
    /// Set for bones that reach for places together with their parent, such as a lower arm:
    /// the way the joint between them bends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Vec3>,
    /// Rotation away from the rest, before that of the parent.
    #[serde(default, skip_serializing_if = "is_unturned")]
    pub turn: Quat,
    /// Distance from the rest in meters. Here only bones without a parent get one, but those
    /// of other programs can all have it.
    #[serde(default, skip_serializing_if = "is_unmoved")]
    pub shift: Vec3,
}

fn is_unturned(turn: &Quat) -> bool {
    *turn == Quat::IDENTITY
}

fn is_unmoved(shift: &Vec3) -> bool {
    *shift == Vec3::ZERO
}

/// The bones of one model. Parents always come before their children.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rig {
    pub(crate) bones: Vec<Bone>,
    /// Place on the x axis between the left and the right side.
    #[serde(default)]
    middle: f32,
    /// Saved poses in the order of their list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    poses: Vec<Pose>,
    /// Animations in the order of their list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) clips: Vec<Arc<Clip>>,
    /// Shape keys that the clips move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) shapes: Vec<ShapeTrack>,
}

impl Rig {
    /// `unit` is the length of the axes of the object in meters.
    fn fitted(fitted: Fitted, unit: Vec3) -> Self {
        let bones = fitted.bones.into_iter().enumerate().map(|(i, bone)| Bone {
            id: i as BoneId,
            name: bone.name,
            parent: bone.parent.map(|p| p as BoneId),
            head: bone.head / unit,
            tail: bone.tail / unit,
            bend: bone.bend,
            turn: Quat::IDENTITY,
            shift: Vec3::ZERO,
        });
        Self { bones: bones.collect(), middle: fitted.middle / unit.x, ..Self::default() }
    }

    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    pub fn index(&self, id: BoneId) -> Option<usize> {
        self.bones.iter().position(|b| b.id == id)
    }

    pub fn get(&self, id: BoneId) -> Option<&Bone> {
        self.bones.iter().find(|b| b.id == id)
    }

    pub fn find(&self, name: &str) -> Option<&Bone> {
        self.bones.iter().find(|b| b.name == name)
    }

    fn require(&self, id: BoneId) -> Result<usize> {
        self.index(id).ok_or_else(|| "this bone does not exist".into())
    }

    pub fn children(&self, id: BoneId) -> impl Iterator<Item = &Bone> {
        self.bones.iter().filter(move |b| b.parent == Some(id))
    }

    /// The same bone on the other side.
    pub fn twin(&self, id: BoneId) -> Option<&Bone> {
        self.find(&other_side(&self.get(id)?.name)?)
    }

    pub fn is_posed(&self) -> bool {
        self.bones.iter().any(|b| !is_unturned(&b.turn) || !is_unmoved(&b.shift))
    }

    fn parent_index(&self, i: usize) -> Option<usize> {
        self.bones[i].parent.and_then(|p| self.index(p))
    }

    /// Lines of the bones at rest, in meters.
    pub fn segments(&self, unit: Vec3) -> Vec<Segment> {
        self.bones.iter().map(|b| Segment { head: b.head * unit, tail: b.tail * unit }).collect()
    }

    /// How the bones move away from their rest, in meters.
    pub fn movements(&self, unit: Vec3) -> Vec<glam::Affine3A> {
        let joint = |(i, b): (usize, &Bone)| Joint {
            parent: self.parent_index(i),
            head: b.head * unit,
            turn: b.turn,
            shift: b.shift,
        };
        movements(&self.bones.iter().enumerate().map(joint).collect::<Vec<_>>())
    }

    /// Lines of the bones in their pose, in meters.
    pub fn posed(&self, unit: Vec3) -> Vec<Segment> {
        let ends = self.segments(unit).into_iter().zip(self.movements(unit));
        ends.map(|(s, m)| Segment { head: m.transform_point3(s.head), tail: m.transform_point3(s.tail) }).collect()
    }

    /// Checks bones that come from files.
    pub(crate) fn validate(&self) -> Result {
        if self.bones.is_empty() || self.bones.len() > MAX_BONES || !self.middle.is_finite() {
            return Err(format!("a skeleton needs 1 to {MAX_BONES} bones"));
        }
        let (mut ids, mut names) = (HashSet::new(), HashSet::new());
        for bone in &self.bones {
            let is_sound = bone.head.is_finite()
                && bone.tail.is_finite()
                && bone.shift.is_finite()
                && bone.bend.is_none_or(|b| b.is_finite())
                && bone.turn.is_finite()
                && bone.turn.is_normalized();
            // A bone cannot be its own parent when parents come first.
            if !is_sound || bone.parent.is_some_and(|p| !ids.contains(&p)) {
                return Err(format!("the bone '{}' is damaged", bone.name));
            }
            if !ids.insert(bone.id) || !names.insert(&bone.name) {
                return Err(format!("the bone '{}' exists twice", bone.name));
            }
        }
        self.validate_poses()?;
        self.validate_shapes()?;
        self.validate_clips()
    }
}

/// Name of the same bone on the other side, for bones that have one.
fn other_side(name: &str) -> Option<String> {
    let [left, right] = SIDES;
    let swap = |from: &str, to: &str| name.strip_prefix(from).map(|rest| format!("{to}{rest}"));
    swap(left, right).or_else(|| swap(right, left))
}
