//! Ready movements for skeletons with two legs. They become clips like all others.

mod moves;

use super::{Clip, Easing, Key, Result};
use crate::rig::{Bone, Rig};
use glam::{Quat, Vec3};
use polyonga_geometry::rig::Segment;
use serde::{Deserialize, Serialize};

/// Arms that stick out farther from the body are lowered to this angle.
const ARM_ANGLE: f32 = 14.0;
/// Distance of the feet from the ground that needs no more keys, in lengths of a leg.
const NEAR: f32 = 0.02;
const LEGS: [[&str; 3]; 2] =
    [["left_upper_leg", "left_lower_leg", "left_foot"], ["right_upper_leg", "right_lower_leg", "right_foot"]];
const ARMS: [[&str; 2]; 2] = [["left_upper_arm", "left_lower_arm"], ["right_upper_arm", "right_lower_arm"]];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Starter {
    Idle,
    Walk,
    Run,
    Jump,
}

/// Angles in degrees.
#[derive(Clone, Copy, Debug, Default)]
struct Leg {
    /// Thigh toward the front.
    hip: f32,
    knee: f32,
    /// Tip of the foot upward, against the ground.
    toes: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Arm {
    /// Toward the front.
    swing: f32,
    elbow: f32,
}

/// The body at one frame. The left side comes first.
#[derive(Clone, Copy, Debug, Default)]
struct Moment {
    frame: u32,
    /// Upper body toward the front.
    lean: f32,
    /// Left side of the hips toward the front. The shoulders turn the other way.
    twist: f32,
    /// Height of the lower foot above the ground, in lengths of a leg.
    lift: f32,
    legs: [Leg; 2],
    arms: [Arm; 2],
    /// How the hips go on, which carries the body through the air.
    easing: Easing,
}

impl Starter {
    pub const ALL: [Self; 4] = [Self::Idle, Self::Walk, Self::Run, Self::Jump];

    pub fn kind(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Jump => "jump",
        }
    }

    /// Length in frames, whether it repeats, and the poses.
    fn moves(self) -> (u32, bool, Vec<Moment>) {
        match self {
            Self::Idle => (60, true, moves::idle()),
            Self::Walk => (32, true, moves::walk()),
            Self::Run => (20, true, moves::run()),
            Self::Jump => (36, false, moves::jump()),
        }
    }
}

impl Rig {
    /// Whether the ready movements fit.
    pub fn is_person(&self) -> bool {
        self.find("hips").is_some_and(|b| b.parent.is_none()) && LEGS.iter().flatten().all(|b| self.find(b).is_some())
    }

    /// Adds a ready movement as a new clip. `unit` is the length of the axes in meters.
    pub fn add_starter(&mut self, starter: Starter, name: &str, unit: Vec3) -> Result {
        if !self.is_person() {
            return Err("ready clips need the skeleton of a person".into());
        }
        let mut rest = self.clone();
        rest.reset_pose(None);
        rest.add_clip(name)?;
        let (length, loops, moments) = starter.moves();
        let ground = Ground::new(&rest, unit);
        let poses: Vec<_> = moments.iter().map(|m| (m, m.pose(&rest, &ground))).collect();
        // A bone that never leaves its rest needs no keys.
        let is_moved = |b: &Bone| b.turn != Quat::IDENTITY || b.shift != Vec3::ZERO;
        let is_used = |&i: &usize| poses.iter().any(|(_, pose)| is_moved(&pose.bones[i]));
        let used: Vec<usize> = (0..rest.bones.len()).filter(is_used).collect();
        rest.edit_clip(name.trim(), |clip| {
            (clip.length, clip.loops) = (length, loops);
            for (moment, pose) in &poses {
                for bone in used.iter().map(|&i| &pose.bones[i]) {
                    let easing = if bone.parent.is_none() { moment.easing } else { Easing::Smooth };
                    clip.put(bone.id, Key { frame: moment.frame, turn: bone.turn, shift: bone.shift, easing });
                }
            }
            Ok(())
        })?;
        let mut clip = rest.clip(name.trim()).ok_or("this clip does not exist")?.as_ref().clone();
        ground.hold(&rest, &mut clip, &moments);
        rest.edit_clip(name.trim(), |old| {
            *old = clip;
            Ok(())
        })?;
        self.clips = rest.clips;
        Ok(())
    }
}

/// Rotation toward the front for things that hang down.
fn forward(degrees: f32) -> Quat {
    Quat::from_rotation_x(-degrees.to_radians())
}

fn around(degrees: f32) -> Quat {
    Quat::from_rotation_y(degrees.to_radians())
}

/// Brings an arm from its rest to the side of the body.
fn lowered(arm: &Segment) -> Quat {
    let along = (arm.tail - arm.head).normalize_or(Vec3::NEG_Y);
    let excess = along.angle_between(Vec3::NEG_Y) - ARM_ANGLE.to_radians();
    if excess <= 0.0 {
        return Quat::IDENTITY;
    }
    // An arm that points straight up can go down on either side.
    let axis = along.cross(Vec3::NEG_Y).normalize_or(Vec3::Z);
    Quat::from_axis_angle(axis, excess)
}

/// Where the feet of a skeleton stand at rest.
struct Ground {
    unit: Vec3,
    lines: Vec<Segment>,
    feet: Vec<usize>,
    hips: usize,
    /// Length of a leg.
    leg: f32,
}

impl Ground {
    fn new(rest: &Rig, unit: Vec3) -> Self {
        let lines = rest.segments(unit);
        let is_foot = |b: &Bone| LEGS.iter().any(|leg| leg[2] == b.name);
        let feet: Vec<usize> = (0..lines.len()).filter(|&i| is_foot(&rest.bones[i])).collect();
        let hips = rest.bones.iter().position(|b| b.name == "hips").unwrap_or(0);
        let leg = feet.iter().map(|&i| lines[hips].head.y - lines[i].head.y).fold(0.0, f32::max);
        Self { unit, lines, feet, hips, leg }
    }

    /// Height of the lower foot, against where it stands at rest.
    fn height(&self, rig: &Rig) -> f32 {
        let posed = rig.posed(self.unit);
        let rise = |&i: &usize| {
            let line = &self.lines[i];
            (posed[i].head.y - line.head.y).min(posed[i].tail.y - line.tail.y)
        };
        self.feet.iter().map(rise).fold(f32::INFINITY, f32::min)
    }

    /// Adds keys to the hips where a foot would leave the ground or sink into it on its way
    /// from one pose to the next.
    fn hold(&self, rest: &Rig, clip: &mut Clip, moments: &[Moment]) {
        let next = moments.iter().skip(1).map(|m| (m.frame, m.lift)).chain([(clip.length, moments[0].lift)]);
        for (from, to) in moments.iter().zip(next) {
            if from.lift > 0.0 || to.1 > 0.0 {
                continue;
            }
            // Every key gets closer, so few are enough.
            for _ in 0..3 {
                let frames = from.frame + 1..to.0;
                let heights = frames.map(|f| (f, self.height(&rest.at_frame(clip, f as f32))));
                let Some((frame, height)) = heights.max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())) else { break };
                if height.abs() < NEAR * self.leg {
                    break;
                }
                let pose = rest.at_frame(clip, frame as f32);
                let hips = &pose.bones[self.hips];
                let shift = hips.shift - Vec3::Y * height;
                clip.put(hips.id, Key { frame, turn: hips.turn, shift, easing: Easing::Smooth });
            }
        }
    }
}

impl Moment {
    /// The skeleton at this moment, with its lower foot on the ground.
    fn pose(&self, rest: &Rig, ground: &Ground) -> Rig {
        let mut out = rest.clone();
        let mut turn = |name: &str, turn: Quat| {
            if let Some(bone) = out.bones.iter_mut().find(|b| b.name == name) {
                bone.turn = turn.normalize();
            }
        };
        let bend = forward(-self.lean / 2.0);
        turn("hips", around(-self.twist));
        turn("spine", around(self.twist) * bend);
        turn("chest", around(self.twist) * bend);
        // The head goes on looking ahead.
        turn("head", around(-self.twist) * forward(self.lean * 0.8));
        for (leg, names) in self.legs.iter().zip(LEGS) {
            turn(names[0], forward(leg.hip));
            turn(names[1], forward(-leg.knee));
            turn(names[2], forward(leg.toes - leg.hip + leg.knee));
        }
        for (arm, names) in self.arms.iter().zip(ARMS) {
            let Some(i) = rest.bones.iter().position(|b| b.name == names[0]) else { continue };
            let low = lowered(&ground.lines[i]);
            turn(names[0], forward(arm.swing) * low);
            turn(names[1], low.inverse() * forward(arm.elbow) * low);
        }
        out.bones[ground.hips].shift = Vec3::Y * (self.lift * ground.leg - ground.height(&out));
        out
    }
}
