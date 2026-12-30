//! Clips. Files only know straight ways between keys, so the curves are measured at every
//! frame, and keys that change nothing are left out again.

use super::skin::Joints;
use super::writer::Writer;
use crate::curve::{Curve, needed, shift_error, turn_error};
use glam::{Quat, Vec3};
use polyonga_core::clip::Track;
use polyonga_core::{BoneId, Clip, Easing, Rig};
use serde_json::json;
use std::collections::HashMap;

/// Part of a frame in which a bone goes on from a key that it holds.
const JUMP: f32 = 0.01;

/// Bones that move in any clip. Every clip sets all of them, so that nothing stays behind
/// from the clip before.
pub(crate) fn moved_bones(rig: &Rig) -> Vec<BoneId> {
    let is_moved = |id: &BoneId| rig.clips().iter().any(|c| c.track(*id).is_some());
    rig.bones().iter().map(|b| b.id).filter(is_moved).collect()
}

/// Bones that also leave their place in any clip.
fn shifted_bones(rig: &Rig) -> Vec<BoneId> {
    let tracks = rig.clips().iter().flat_map(|c| c.tracks());
    tracks.filter(|t| t.keys().iter().any(|k| k.shift != Vec3::ZERO)).map(|t| t.bone).collect()
}

impl Writer {
    pub(super) fn clips(&mut self, joints: &Joints, model: &str) {
        let (moved, shifted) = (moved_bones(joints.rig), shifted_bones(joints.rig));
        if moved.is_empty() {
            return;
        }
        for clip in joints.rig.clips() {
            let (mut channels, mut samplers) = (Vec::new(), Vec::new());
            let mut times = HashMap::new();
            let mut add = |writer: &mut Self, bone: usize, path: &str, frames: Vec<f32>, values: Vec<f32>| {
                let key: Vec<u32> = frames.iter().map(|f| f.to_bits()).collect();
                let input = *times.entry(key).or_insert_with(|| writer.times(&frames, clip.rate));
                let kind = if path == "rotation" { "VEC4" } else { "VEC3" };
                let output = writer.floats(&values, kind, frames.len(), None);
                channels.push(json!({
                    "sampler": samplers.len(), "target": { "node": joints.first + bone, "path": path },
                }));
                samplers.push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
            };
            for (i, bone) in joints.rig.bones().iter().enumerate().filter(|(_, b)| moved.contains(&b.id)) {
                let (turns, shifts) = measure(clip, bone.id, joints.is_mirrored);
                let kept = needed(&turns, turn_error);
                let values = kept.iter().flat_map(|&k| turns[k].1.to_array()).collect();
                add(self, i, "rotation", kept.iter().map(|&k| turns[k].0).collect(), values);
                if shifted.contains(&bone.id) {
                    let kept = needed(&shifts, shift_error);
                    let values = kept.iter().flat_map(|&k| (joints.places[i] + shifts[k].1).to_array()).collect();
                    add(self, i, "translation", kept.iter().map(|&k| shifts[k].0).collect(), values);
                }
            }
            // Several models can have a clip of the same name.
            let ending = self.names.clip_ending(clip);
            let name = format!("{}{ending}", clip.name);
            let is_taken = self.animations.iter().any(|a| a["name"] == name.as_str());
            let name = if is_taken { format!("{} ({model}){ending}", clip.name) } else { name };
            // Files have no other place for it. Only few programs look there.
            let extras = json!({ "loop": clip.loops });
            self.animations.push(json!({ "name": name, "channels": channels, "samplers": samplers, "extras": extras }));
        }
    }

    fn times(&mut self, frames: &[f32], rate: u32) -> usize {
        let seconds: Vec<f32> = frames.iter().map(|f| f / rate as f32).collect();
        let index = self.floats(&seconds, "SCALAR", seconds.len(), None);
        self.accessors[index]["min"] = json!([seconds[0]]);
        self.accessors[index]["max"] = json!([seconds[seconds.len() - 1]]);
        index
    }
}

/// Rotation and distance from the rest at every frame.
fn measure(clip: &Clip, bone: BoneId, is_mirrored: bool) -> (Curve<Quat>, Curve<Vec3>) {
    let track = clip.track(bone);
    let mut frames: Vec<f32> = (0..=clip.length).map(|f| f as f32).collect();
    frames.extend(track.iter().flat_map(|t| jumps(clip, t)));
    frames.sort_by(f32::total_cmp);
    let (mut turns, mut shifts) = (Vec::new(), Vec::new());
    let mut last = Quat::IDENTITY;
    for frame in frames {
        let (mut turn, mut shift) =
            track.map_or((Quat::IDENTITY, Vec3::ZERO), |t| t.at(frame, clip.length, clip.loops));
        if is_mirrored {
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

/// Moments right before the keys that end a pose which is held.
fn jumps(clip: &Clip, track: &Track) -> Vec<f32> {
    let keys = &track.keys()[..track.keys().partition_point(|k| k.frame <= clip.length)];
    let before = |i: usize| if i > 0 { keys.get(i - 1) } else { keys.last().filter(|_| clip.loops) };
    let is_jump = |i: &usize| keys[*i].frame > 0 && before(*i).is_some_and(|k| k.easing == Easing::Hold);
    (0..keys.len()).filter(is_jump).map(|i| keys[i].frame as f32 - JUMP).collect()
}
