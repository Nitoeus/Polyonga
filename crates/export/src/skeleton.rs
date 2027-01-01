//! Skeletons as model files know them: bones that are not turned at rest, in meters.

use crate::curve::Curve;
use glam::{Mat4, Quat, Vec3};
use polyonga_core::clip::Track;
use polyonga_core::geometry::rig::Influences;
use polyonga_core::rig::RigSpace;
use polyonga_core::{BoneId, Clip, Document, Easing, Object, Rig};

/// Part of a frame in which a bone goes on from a key that it holds.
const JUMP: f32 = 0.01;

pub(crate) struct Skeleton<'a> {
    pub rig: &'a Rig,
    space: RigSpace,
    /// Beginnings of the bones.
    pub heads: Vec<Vec3>,
    /// The model is mirrored, which files can only express in its points.
    is_mirrored: bool,
}

impl<'a> Skeleton<'a> {
    pub fn new(doc: &Document, root: &'a Object) -> Result<Self, String> {
        let rig = root.rig.as_ref().ok_or("this object has no skeleton")?;
        let space = doc.rig_space(root.id);
        let is_mirrored = space.to_world.determinant() < 0.0;
        let mut out = Self { rig, space, heads: Vec::new(), is_mirrored };
        out.heads = rig.bones().iter().map(|b| out.flip().transform_point3(b.head * space.unit)).collect();
        Ok(out)
    }

    fn flip(&self) -> Mat4 {
        Mat4::from_scale(if self.is_mirrored { Vec3::new(-1.0, 1.0, 1.0) } else { Vec3::ONE })
    }

    /// Leads from the project to the bones.
    pub fn to_bones(&self) -> Mat4 {
        self.flip() * self.space.to_world.inverse()
    }

    /// Place of the skeleton, for an object at `at`. It is in meters, whatever the size of
    /// the object is.
    pub fn place(&self, at: Mat4) -> Mat4 {
        at * Mat4::from_scale(self.space.unit.recip()) * self.flip()
    }

    pub fn parent(&self, bone: usize) -> Option<usize> {
        self.rig.bones()[bone].parent.and_then(|p| self.rig.index(p))
    }

    /// Way from the beginning of the parent to that of the bone.
    pub fn step(&self, bone: usize) -> Vec3 {
        self.heads[bone] - self.parent(bone).map_or(Vec3::ZERO, |p| self.heads[p])
    }

    /// A direction of the skeleton in the file. `is_scaled` when it also has a length.
    pub fn direction(&self, way: Vec3, is_scaled: bool) -> Vec3 {
        self.flip().transform_vector3(if is_scaled { way * self.space.unit } else { way })
    }

    /// Rotation and distance from the rest at every frame.
    pub fn measure(&self, clip: &Clip, bone: BoneId) -> (Curve<Quat>, Curve<Vec3>) {
        let track = clip.track(bone);
        let (mut turns, mut shifts) = (Vec::new(), Vec::new());
        let mut last = Quat::IDENTITY;
        for frame in moments(clip, track) {
            let (mut turn, mut shift) =
                track.map_or((Quat::IDENTITY, Vec3::ZERO), |t| t.at(frame, clip.length, clip.loops));
            if self.is_mirrored {
                turn = Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w);
                shift.x = -shift.x;
            }
            // Some programs do not know that a rotation can be written in two ways.
            last = if turn.dot(last) < 0.0 { -turn } else { turn };
            turns.push((frame, last));
            shifts.push((frame, shift));
        }
        (turns, shifts)
    }
}

/// Bones that move in any clip. Every clip sets all of them, so that nothing stays behind
/// from the clip before.
pub(crate) fn moved_bones(rig: &Rig) -> Vec<BoneId> {
    let is_moved = |id: &BoneId| rig.clips().iter().any(|c| c.track(*id).is_some());
    rig.bones().iter().map(|b| b.id).filter(is_moved).collect()
}

/// Bones that also leave their place in any clip.
pub(crate) fn shifted_bones(rig: &Rig) -> Vec<BoneId> {
    let tracks = rig.clips().iter().flat_map(|c| c.tracks());
    tracks.filter(|t| t.keys().iter().any(|k| k.shift != Vec3::ZERO)).map(|t| t.bone).collect()
}

/// Every frame of a clip, and the moments in between where something jumps.
pub(crate) fn moments<'a>(clip: &Clip, tracks: impl IntoIterator<Item = &'a Track>) -> Vec<f32> {
    let mut frames: Vec<f32> = (0..=clip.length).map(|f| f as f32).collect();
    frames.extend(tracks.into_iter().flat_map(|t| jumps(clip, t)));
    frames.sort_by(f32::total_cmp);
    frames.dedup();
    frames
}

/// Moments right before the keys that end a pose which is held.
fn jumps(clip: &Clip, track: &Track) -> Vec<f32> {
    let keys = &track.keys()[..track.keys().partition_point(|k| k.frame <= clip.length)];
    let before = |i: usize| if i > 0 { keys.get(i - 1) } else { keys.last().filter(|_| clip.loops) };
    let is_jump = |i: &usize| keys[*i].frame > 0 && before(*i).is_some_and(|k| k.easing == Easing::Hold);
    (0..keys.len()).filter(is_jump).map(|i| keys[i].frame as f32 - JUMP).collect()
}

/// Names every bone once, leaves unused places at zero and makes the shares sum up to one.
/// Other programs refuse files without that.
pub(crate) fn tidy(shares: &Influences) -> Influences {
    let mut out = Influences::default();
    let mut count = 0;
    for &(bone, share) in shares.iter().filter(|s| s.1 > 0.0) {
        match out[..count].iter_mut().find(|o| o.0 == bone) {
            Some(known) => known.1 += share,
            None => {
                out[count] = (bone, share);
                count += 1;
            }
        }
    }
    let sum: f32 = out.iter().map(|o| o.1).sum();
    if sum > 0.0 {
        out.iter_mut().for_each(|o| o.1 /= sum);
    } else {
        out[0].1 = 1.0;
    }
    out
}
