//! Animations of a skeleton as clips. Bones of files are turned at rest and ours are not,
//! so every frame is measured, and only the keys that are needed stay.

use super::channel::{Kind, Movement, distance};
use super::file::{File, Result, damaged};
use super::format::Animation;
use super::notes::{self, Notes};
use super::skeleton::Skeleton;
use super::tree::{Pose, Tree};
use crate::curve::{Curve, needed, shift_error, turn_error};
use glam::{Mat4, Quat, Vec3};
use polyonga_core::clip::{Key, MAX_LENGTH};
use polyonga_core::{Easing, Rig};
use std::collections::HashMap;

/// Frames per second that are tried, the most common ones first.
const RATES: [u32; 9] = [30, 24, 25, 60, 50, 48, 15, 100, 120];
/// Part of a frame that a key may be off.
const OFF: f32 = 0.025;
/// Part of a frame before the next one, to see whether a pose is held until there.
const BEFORE: f32 = 0.02;
/// Changes within a single frame that are at least this large can be jumps.
const JUMP: f32 = 10.0;

type Turned = (Quat, Vec3);

pub struct Clips<'a> {
    pub file: &'a File,
    pub tree: &'a Tree,
    pub skeleton: &'a Skeleton,
}

/// The movements of one clip by their nodes.
type Movements = HashMap<usize, Vec<Movement>>;

impl Clips<'_> {
    pub fn add_to(&self, rig: &mut Rig, notes: &mut Notes) -> Result {
        for animation in &self.file.parts.animations {
            let movements = self.movements(animation)?;
            if movements.is_empty() {
                continue;
            }
            let times = || movements.values().flatten().flat_map(|m| m.times.iter().copied());
            let (start, end) = (times().fold(f32::INFINITY, f32::min), times().fold(0.0, f32::max));
            let is_whole = |rate: u32| {
                times().all(|t| {
                    let frame = (t - start) * rate as f32;
                    (frame - frame.round()).abs() < OFF
                })
            };
            let rate = RATES.into_iter().find(|&r| is_whole(r)).unwrap_or(RATES[0]);
            let length = ((end - start) * rate as f32).round().max(1.0);
            let given = animation.name.trim();
            let plain = given.strip_suffix("-loop").filter(|n| !n.is_empty());
            let name = free_name(rig, plain.unwrap_or(if given.is_empty() { "clip" } else { given }));
            // The skeleton is at rest, so the new clip has no keys yet.
            if length > MAX_LENGTH as f32 || rig.add_clip(&name).is_err() {
                notes.add(notes::CLIPS);
                continue;
            }
            let length = length as u32;
            let mut bones: Vec<Vec<Turned>> = vec![Vec::new(); self.skeleton.joints.len()];
            let mut held: Vec<Vec<bool>> = vec![Vec::new(); bones.len()];
            for frame in 0..=length {
                let at = |frame: f32| {
                    let seconds = start + frame / rate as f32;
                    // Keys right at a frame count for it, whatever rounding does.
                    self.pose(&movements, seconds + (seconds * 2e-7).max(1e-5))
                };
                let (pose, has_sizes) = at(frame as f32);
                notes.add_if(has_sizes, notes::SIZES);
                let before = (frame > 0).then(|| at(frame as f32 - BEFORE).0);
                for (i, &turned) in pose.iter().enumerate() {
                    if let Some((before, &last)) = before.as_ref().zip(bones[i].last()) {
                        held[i].push(distance(before[i], last) < 2.0 && distance(turned, last) > JUMP);
                    }
                    bones[i].push(turned);
                }
            }
            let is_closed = bones.iter().all(|b| distance(b[0], b[b.len() - 1]) < 5.0);
            let loops = animation.extras["loop"].as_bool().unwrap_or(plain.is_some() || is_closed);
            let ids: Vec<u16> = rig.bones().iter().map(|b| b.id).collect();
            rig.edit_clip(&name, |clip| {
                (clip.rate, clip.length, clip.loops) = (rate, length, loops);
                for ((id, frames), held) in ids.into_iter().zip(&bones).zip(&held) {
                    keys(frames, held).into_iter().for_each(|key| clip.put(id, key));
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn movements(&self, animation: &Animation) -> Result<Movements> {
        let mut out = Movements::new();
        for channel in &animation.channels {
            let Some(node) = channel.target.node.filter(|n| self.skeleton.chain.contains(n)) else { continue };
            let kind = match channel.target.path.as_str() {
                "translation" => Kind::Shift,
                "rotation" => Kind::Turn,
                "scale" => Kind::Size,
                _ => continue,
            };
            let sampler = animation.samplers.get(channel.sampler);
            let sampler = sampler.ok_or_else(|| damaged("an animation is not complete"))?;
            out.entry(node).or_default().push(Movement::read(self.file, sampler, kind)?);
        }
        Ok(out)
    }

    fn pose(&self, movements: &Movements, seconds: f32) -> (Vec<Turned>, bool) {
        let mut places = vec![Mat4::IDENTITY; self.tree.places.len()];
        for &node in &self.skeleton.chain {
            let mut pose = Pose::of(&self.file.parts.nodes[node]);
            movements.get(&node).into_iter().flatten().for_each(|m| m.apply(seconds, &mut pose));
            let above = self.tree.parents[node].map_or(Mat4::IDENTITY, |p| places[p]);
            places[node] = above * pose.matrix();
        }
        self.skeleton.pose(&places)
    }
}

fn free_name(rig: &Rig, name: &str) -> String {
    let numbered = (2..).map(|n| format!("{name}_{n}"));
    let mut names = std::iter::once(name.to_owned()).chain(numbered);
    names.find(|n| rig.clip(n).is_none()).unwrap_or_default()
}

/// The keys that a bone needs. `held` tells for every frame but the first whether the bone
/// jumps to it.
fn keys(frames: &[Turned], held: &[bool]) -> Vec<Key> {
    let (mut turns, mut shifts): (Curve<Quat>, Curve<Vec3>) = (Vec::new(), Vec::new());
    let mut last = Quat::IDENTITY;
    for (frame, &(turn, shift)) in frames.iter().enumerate() {
        // The same rotation can be written in two ways.
        last = if turn.dot(last) < 0.0 { -turn } else { turn };
        turns.push((frame as f32, last));
        shifts.push((frame as f32, shift));
    }
    let mut kept = needed(&turns, turn_error);
    kept.extend(needed(&shifts, shift_error));
    kept.sort_unstable();
    kept.dedup();
    let is_still = kept.len() == 2 && distance(frames[0], frames[frames.len() - 1]) < 1.0;
    if is_still {
        if frames[0] == (Quat::IDENTITY, Vec3::ZERO) {
            return Vec::new();
        }
        kept.truncate(1);
    }
    let mut out: Vec<Key> = Vec::with_capacity(kept.len());
    for i in kept {
        let is_held = held.get(i).copied().unwrap_or(false);
        if let Some(before) = out.last_mut().filter(|k| is_held && k.easing == Easing::Linear)
            && distance((before.turn, before.shift), frames[i]) < 2.0
        {
            // One key holds the pose until the jump.
            before.easing = Easing::Hold;
            continue;
        }
        let easing = if is_held { Easing::Hold } else { Easing::Linear };
        out.push(Key { frame: i as u32, turn: turns[i].1, shift: shifts[i].1, easing });
    }
    out
}
