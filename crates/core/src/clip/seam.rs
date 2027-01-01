//! Whether a clip that repeats goes on without a visible jump.

use super::{Clip, Easing, Track};
use crate::rig::BoneId;
use glam::{Quat, Vec3};

/// Smaller jumps cannot be seen.
const TURN: f32 = 0.5;
const SHIFT: f32 = 0.002;
const SHAPE: f32 = 0.02;
/// Change of the speed in degrees per frame that looks like a hit.
const JOLT: f32 = 1.5;
/// Part of a frame over which the speed is measured.
const MOMENT: f32 = 0.1;

/// What can be seen where the end of a clip meets its start, each with the worst bone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seam {
    /// Degrees between the last and the first pose.
    pub turn: Option<(BoneId, f32)>,
    /// Meters between them.
    pub shift: Option<(BoneId, f32)>,
    /// Difference between the values of a shape key.
    pub shape: Option<(BoneId, f32)>,
    /// Sudden change of the speed, in degrees per frame.
    pub jolt: Option<(BoneId, f32)>,
}

impl Seam {
    pub fn is_smooth(&self) -> bool {
        *self == Self::default()
    }
}

impl Clip {
    /// Compares the end with the start, as if the clip repeats.
    pub fn seam(&self) -> Seam {
        let mut out = Seam::default();
        let keep = |worst: &mut Option<(BoneId, f32)>, bone: BoneId, value: f32, limit: f32| {
            if value > worst.map_or(limit, |w| w.1) {
                *worst = Some((bone, value));
            }
        };
        for track in self.tracks() {
            let at = |frame: f32| track.at(frame, self.length, true);
            // Steps are meant to jump.
            if holds_at_end(track, self.length) {
                continue;
            }
            let (end, start) = (at(self.length as f32), at(0.0));
            if track.bone >= crate::rig::FIRST_SHAPE {
                keep(&mut out.shape, track.bone, (end.1.x - start.1.x).abs(), SHAPE);
                continue;
            }
            let turn = between(end.0, start.0).length().to_degrees();
            keep(&mut out.turn, track.bone, turn, TURN);
            keep(&mut out.shift, track.bone, end.1.distance(start.1), SHIFT);
            if turn <= TURN {
                let change = |moment: f32| {
                    let before = between(at(self.length as f32 - moment).0, end.0);
                    (between(start.0, at(moment).0) - before) / moment
                };
                // What is left for an endless short moment. Fast curves change their speed too.
                let jolt = change(MOMENT / 2.0) * 2.0 - change(MOMENT);
                keep(&mut out.jolt, track.bone, jolt.length().to_degrees(), JOLT);
            }
        }
        out
    }

    /// Lets the end run into the start: the clip repeats, and keys at its end that would
    /// hide the first ones go away.
    pub fn join(&mut self) {
        self.loops = true;
        let end = self.length;
        for track in &mut self.tracks {
            if track.key(0).is_some() {
                track.retain(|k| k.frame != end);
            }
        }
    }
}

fn holds_at_end(track: &Track, length: u32) -> bool {
    track.keys().iter().rfind(|k| k.frame < length).is_some_and(|k| k.easing == Easing::Hold)
}

/// Small rotation from one direction to another, as its axis times its angle.
fn between(from: Quat, to: Quat) -> Vec3 {
    let turn = to * from.inverse();
    let turn = if turn.w < 0.0 { -turn } else { turn };
    // More exact for small angles than the arc cosine.
    let sine = turn.xyz().length();
    if sine < 1e-9 { Vec3::ZERO } else { turn.xyz() / sine * 2.0 * sine.atan2(turn.w) }
}
