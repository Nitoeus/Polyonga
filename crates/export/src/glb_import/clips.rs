//! Animations of a skeleton as clips. Bones of files are turned at rest and ours are not,
//! so every frame is measured, and only the keys that are needed stay.

use super::acting::{Actor, Mix, perform};
use super::channel::{Kind, Line, Movement, distance};
use super::file::{File, Result, damaged};
use super::format::Animation;
use super::names::short;
use super::notes::{self, Notes};
use super::skeleton::Skeleton;
use super::tree::{Pose, Tree};
use crate::curve::{Curve, needed, shift_error, turn_error};
use glam::{Mat4, Quat, Vec3};
use polyonga_core::clip::{Key, MAX_LENGTH};
use polyonga_core::{Easing, Rig};
use std::collections::{HashMap, HashSet};

/// Frames per second that are tried, the most common ones first.
const RATES: [u32; 9] = [30, 24, 25, 60, 50, 48, 15, 100, 120];
/// Part of a frame that a key may be off.
const OFF: f32 = 0.025;
/// Part of a frame before the next one, to see whether a pose is held until there.
const BEFORE: f32 = 0.02;
/// Changes within a single frame that are at least this large can be jumps.
const JUMP: f32 = 10.0;

/// Keys and values of one clip.
const MOST_KEYS: usize = 24_000_000;
/// Keys and values of all clips together, because small files can use the same ones many times.
const MOST_READ: usize = MOST_KEYS * 8;
/// Nodes of all frames of all clips together.
const MOST_PLACES: usize = 50_000_000;
/// Keys that stay, of all clips together.
const MOST_KEPT: usize = 6_000_000;

/// What the clips of all skeletons needed so far.
#[derive(Default)]
pub struct Measured {
    read: usize,
    places: usize,
    kept: usize,
}

/// How a bone is turned and moved. Values of shape keys stand in place of the x of the distance.
type Turned = (Quat, Vec3);

const REST: Turned = (Quat::IDENTITY, Vec3::ZERO);

pub struct Clips<'a> {
    pub file: &'a File,
    pub tree: &'a Tree,
    pub skeleton: &'a Skeleton,
}

/// What moves in one clip.
#[derive(Default)]
struct Movements {
    nodes: HashMap<usize, Vec<Movement>>,
    mixes: Vec<Mix>,
}

/// A shape key that moves in a clip.
struct Moved<'a> {
    /// Its actor and its place there.
    actor: usize,
    act: usize,
    number: usize,
    own: f32,
    mix: &'a Mix,
}

impl Movements {
    fn shapes(&self, actors: &[Actor]) -> Vec<Moved<'_>> {
        let mut out = Vec::new();
        for mix in &self.mixes {
            let acts = actors[mix.actor].acts.iter().enumerate();
            out.extend(acts.map(|(i, a)| Moved { actor: mix.actor, act: i, number: a.number, own: a.own, mix }));
        }
        out
    }

    fn lines(&self) -> impl Iterator<Item = &Line> {
        self.nodes.values().flatten().map(|m| &m.line).chain(self.mixes.iter().map(|m| &m.line))
    }
}

impl Clips<'_> {
    /// Adds all clips to the skeleton. The shape keys of `actors` can get other names.
    pub fn add_to(&self, rig: &mut Rig, actors: &mut [Actor], measured: &mut Measured, notes: &mut Notes) -> Result {
        // Files can have many more nodes than those that matter here.
        let chain = &self.skeleton.chain;
        let index: HashMap<usize, usize> = chain.iter().enumerate().map(|(i, &node)| (node, i)).collect();
        let joints = self.skeleton.joints.len();
        let with_keys: HashMap<usize, usize> = actors.iter().enumerate().map(|(i, a)| (a.node, i)).collect();
        let mut names = Vec::new();
        for animation in &self.file.parts.animations {
            if measured.read > MOST_READ {
                notes.add(notes::CLIPS);
                break;
            }
            let Some(movements) = self.movements(animation, &index, (&with_keys, actors), &mut measured.read)? else {
                notes.add(notes::CLIPS);
                continue;
            };
            if movements.lines().next().is_none() {
                continue;
            }
            let shapes = movements.shapes(actors);
            let times = || movements.lines().flat_map(|line| line.times.iter().copied());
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
            let name = free_name(rig, short(plain.unwrap_or(if given.is_empty() { "clip" } else { given })));
            // The skeleton is at rest, so the new clip has no keys yet.
            let is_long = !length.is_finite() || length > MAX_LENGTH as f32;
            let more = if is_long { 0 } else { (chain.len() + shapes.len()) * (length as usize * 2 + 1) };
            if is_long || measured.places + more > MOST_PLACES || rig.add_clip(&name).is_err() {
                notes.add(notes::CLIPS);
                continue;
            }
            measured.places += more;
            let length = length as u32;
            let at = |frame: f32| {
                let seconds = start + frame / rate as f32;
                // Keys right at a frame count for it, whatever rounding does.
                let seconds = seconds + (seconds * 2e-7).max(1e-5);
                let (mut pose, has_sizes) = self.pose(&index, &movements.nodes, seconds);
                // Shape keys follow after the bones.
                pose.extend(shapes.iter().map(|s| (Quat::IDENTITY, Vec3::X * s.mix.at(s.number, seconds))));
                (pose, has_sizes)
            };
            let tracks = measure(at, length, joints + shapes.len(), notes);
            let is_closed = tracks.iter().all(|t| distance(t.frames[0], t.frames[t.frames.len() - 1]) < 5.0);
            let loops = animation.extras["loop"].as_bool().unwrap_or(plain.is_some() || is_closed);
            let owns = shapes.iter().map(|s| (Quat::IDENTITY, Vec3::X * s.own));
            let rests = std::iter::repeat_n(REST, joints).chain(owns);
            let mut all: Vec<Vec<Key>> = tracks.iter().zip(rests).map(|(track, rest)| keys(track, rest)).collect();
            let more: usize = all.iter().map(Vec::len).sum();
            if measured.kept + more > MOST_KEPT {
                rig.delete_clip(&name)?;
                notes.add(notes::CLIPS);
                continue;
            }
            measured.kept += more;
            let moved = shapes.iter().map(|s| (s.actor, s.act)).zip(all.split_off(joints));
            for ((actor, act), keys) in moved.filter(|(_, keys)| !keys.is_empty()) {
                actors[actor].acts[act].clips.push((names.len(), keys));
            }
            let ids: Vec<u16> = rig.bones().iter().map(|b| b.id).collect();
            rig.edit_clip(&name, |clip| {
                (clip.rate, clip.length, clip.loops) = (rate, length, loops);
                for (id, keys) in ids.into_iter().zip(all) {
                    keys.into_iter().for_each(|key| clip.put(id, key));
                }
                Ok(())
            })?;
            names.push(name);
        }
        perform(actors, rig, &names, notes)
    }

    /// `None` when there are too many keys. The actors come with their places in the list by
    /// their nodes. `read` counts the keys of all clips.
    fn movements(
        &self,
        animation: &Animation,
        chain: &HashMap<usize, usize>,
        (with_keys, actors): (&HashMap<usize, usize>, &[Actor]),
        read: &mut usize,
    ) -> Result<Option<Movements>> {
        let mut out = Movements::default();
        let mut mixed = HashSet::new();
        let mut own = 0;
        *read += animation.channels.len() + 1;
        // Files should move everything once. Otherwise the last one counts.
        for channel in animation.channels.iter().rev() {
            let Some(node) = channel.target.node else { continue };
            let actor = with_keys.get(&node).copied().filter(|_| channel.target.path == "weights");
            let kind = match channel.target.path.as_str() {
                "translation" => Some(Kind::Shift),
                "rotation" => Some(Kind::Turn),
                "scale" => Some(Kind::Size),
                _ => None,
            };
            let kind = kind.filter(|_| chain.contains_key(&node));
            let is_known = match (kind, actor) {
                (Some(kind), _) => out.nodes.entry(node).or_default().iter().any(|m| m.kind == kind),
                (None, Some(actor)) => mixed.contains(&actor),
                (None, None) => continue,
            };
            if is_known {
                continue;
            }
            let sampler = animation.samplers.get(channel.sampler);
            let sampler = sampler.ok_or_else(|| damaged("an animation is not complete"))?;
            let more = self.file.count(sampler.input)?.saturating_add(self.file.count(sampler.output)?);
            if more > MOST_KEYS - own || *read > MOST_READ {
                return Ok(None);
            }
            (own, *read) = (own + more, *read + more);
            if let Some(kind) = kind {
                out.nodes.entry(node).or_default().push(Movement::read(self.file, sampler, kind)?);
            } else if let Some(actor) = actor {
                mixed.insert(actor);
                let least = actors[actor].acts.iter().map(|a| a.number + 1).max().unwrap_or(0);
                out.mixes.push(Mix::read(self.file, sampler, actor, least)?);
            }
        }
        Ok(Some(out))
    }

    /// `index` tells the place of a node in the chain.
    fn pose(
        &self,
        index: &HashMap<usize, usize>,
        movements: &HashMap<usize, Vec<Movement>>,
        seconds: f32,
    ) -> (Vec<Turned>, bool) {
        let mut places: Vec<Mat4> = Vec::with_capacity(self.skeleton.chain.len());
        for &node in &self.skeleton.chain {
            let mut pose = Pose::of(&self.file.parts.nodes[node]);
            movements.get(&node).into_iter().flatten().for_each(|m| m.apply(seconds, &mut pose));
            let above = self.tree.parents[node].map_or(Mat4::IDENTITY, |p| places[index[&p]]);
            places.push(above * pose.matrix());
        }
        self.skeleton.pose(|node| places[index[&node]])
    }
}

/// What one bone or shape key does at every frame.
#[derive(Clone, Default)]
struct Track {
    frames: Vec<Turned>,
    /// For every frame but the first whether it jumps there.
    held: Vec<bool>,
}

fn measure(at: impl Fn(f32) -> (Vec<Turned>, bool), length: u32, count: usize, notes: &mut Notes) -> Vec<Track> {
    let mut out = vec![Track::default(); count];
    for frame in 0..=length {
        let (pose, has_sizes) = at(frame as f32);
        notes.add_if(has_sizes, notes::SIZES);
        let before = (frame > 0).then(|| at(frame as f32 - BEFORE).0);
        for (i, (track, &turned)) in out.iter_mut().zip(&pose).enumerate() {
            if let Some((before, &last)) = before.as_ref().zip(track.frames.last()) {
                track.held.push(distance(before[i], last) < 2.0 && distance(turned, last) > JUMP);
            }
            track.frames.push(turned);
        }
    }
    out
}

fn free_name(rig: &Rig, name: &str) -> String {
    let numbered = (2..).map(|n| format!("{name}_{n}"));
    let mut names = std::iter::once(name.to_owned()).chain(numbered);
    names.find(|n| rig.clip(n).is_none()).unwrap_or_default()
}

/// The keys that a track needs, or none when it stays at its rest.
fn keys(Track { frames, held }: &Track, rest: Turned) -> Vec<Key> {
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
        if distance(frames[0], rest) < 1.0 {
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
