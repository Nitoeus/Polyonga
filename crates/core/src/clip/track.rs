//! The keys of one bone, and how it moves between them.

use super::MAX_LENGTH;
use crate::rig::BoneId;
use glam::{Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};

/// How a bone gets from one key to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    /// Flows through the keys without stopping, and never swings beyond them.
    #[default]
    Smooth,
    Linear,
    /// Starts slowly.
    SpeedUp,
    /// Ends slowly.
    SlowDown,
    /// Stays until the next key.
    Hold,
}

impl Easing {
    pub const ALL: [Self; 5] = [Self::Smooth, Self::Linear, Self::SpeedUp, Self::SlowDown, Self::Hold];

    pub fn kind(self) -> &'static str {
        match self {
            Self::Smooth => "smooth",
            Self::Linear => "linear",
            Self::SpeedUp => "speed_up",
            Self::SlowDown => "slow_down",
            Self::Hold => "hold",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub frame: u32,
    #[serde(default)]
    pub turn: Quat,
    #[serde(default, skip_serializing_if = "is_unmoved")]
    pub shift: Vec3,
    /// The way to the next key.
    #[serde(default, skip_serializing_if = "is_smooth")]
    pub easing: Easing,
}

fn is_unmoved(shift: &Vec3) -> bool {
    *shift == Vec3::ZERO
}

fn is_smooth(easing: &Easing) -> bool {
    *easing == Easing::Smooth
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub bone: BoneId,
    /// By their frames, each of which has one key at most.
    keys: Vec<Key>,
}

impl Track {
    pub(super) fn new(bone: BoneId, key: Key) -> Self {
        Self { bone, keys: vec![key] }
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    pub fn key(&self, frame: u32) -> Option<&Key> {
        self.place(frame).ok().map(|i| &self.keys[i])
    }

    pub(super) fn key_mut(&mut self, frame: u32) -> Option<&mut Key> {
        self.place(frame).ok().map(|i| &mut self.keys[i])
    }

    fn place(&self, frame: u32) -> Result<usize, usize> {
        self.keys.binary_search_by_key(&frame, |k| k.frame)
    }

    /// Adds a key, instead of one that is there already.
    pub(super) fn put(&mut self, key: Key) {
        match self.place(key.frame) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }

    /// The way that goes on after a new key at this frame.
    pub(super) fn easing_at(&self, frame: u32) -> Easing {
        let i = self.keys.partition_point(|k| k.frame <= frame);
        i.checked_sub(1).map_or(Easing::default(), |i| self.keys[i].easing)
    }

    pub(super) fn retain(&mut self, keep: impl FnMut(&Key) -> bool) {
        self.keys.retain(keep);
    }

    /// Changes the poses of all keys, but not their frames.
    pub(super) fn change(&mut self, change: impl FnMut(&mut Key)) {
        self.keys.iter_mut().for_each(change);
    }

    pub(super) fn is_sound(&self) -> bool {
        let is_key =
            |k: &Key| k.frame <= MAX_LENGTH && k.turn.is_finite() && k.turn.is_normalized() && k.shift.is_finite();
        !self.keys.is_empty() && self.keys.iter().all(is_key) && self.keys.is_sorted_by(|a, b| a.frame < b.frame)
    }

    /// Rotation and distance from the rest at a moment, which can be between two frames.
    pub fn at(&self, frame: f32, length: u32, loops: bool) -> (Quat, Vec3) {
        let count = self.keys.partition_point(|k| k.frame <= length);
        let ring = Ring { keys: &self.keys[..count], length, loops };
        ring.at(frame)
    }
}

/// The keys inside of a clip, which go on before the start and after the end when it repeats.
struct Ring<'a> {
    keys: &'a [Key],
    length: u32,
    loops: bool,
}

impl Ring<'_> {
    fn get(&self, i: isize) -> Option<(f32, &Key)> {
        let count = self.keys.len() as isize;
        if (0..count).contains(&i) {
            let key = &self.keys[i as usize];
            return Some((key.frame as f32, key));
        }
        if !self.loops || count == 0 {
            return None;
        }
        // A key at the end stands for the one at the start.
        let meets = self.keys[count as usize - 1].frame - self.keys[0].frame == self.length;
        let count = if meets { count - 1 } else { count };
        let key = &self.keys[i.rem_euclid(count) as usize];
        Some((key.frame as f32 + (i.div_euclid(count) as f32) * self.length as f32, key))
    }

    fn at(&self, frame: f32) -> (Quat, Vec3) {
        let before = self.keys.partition_point(|k| k.frame as f32 <= frame) as isize - 1;
        let (from, to) = match (self.get(before), self.get(before + 1)) {
            (Some(from), Some(to)) => (from, to),
            (Some((_, key)), None) | (None, Some((_, key))) => return (key.turn, key.shift),
            (None, None) => return (Quat::IDENTITY, Vec3::ZERO),
        };
        if to.0 <= from.0 {
            return (from.1.turn, from.1.shift);
        }
        let part = (frame - from.0) / (to.0 - from.0);
        let part = match from.1.easing {
            Easing::Smooth => return self.flow(before, from, to, part),
            Easing::Linear => part,
            Easing::SpeedUp => part * part,
            Easing::SlowDown => part * (2.0 - part),
            Easing::Hold => 0.0,
        };
        (from.1.turn.slerp(to.1.turn, part), from.1.shift.lerp(to.1.shift, part))
    }

    /// Goes through the keys with a speed that fits to their neighbors.
    fn flow(&self, before: isize, from: (f32, &Key), to: (f32, &Key), part: f32) -> (Quat, Vec3) {
        // The two numbers of a rotation that mean the same must not be mixed.
        let near = |turn: Quat, other: Vec4| {
            let turn = Vec4::from(turn);
            if turn.dot(other) < 0.0 { -turn } else { turn }
        };
        let turns = [Vec4::from(from.1.turn), near(to.1.turn, from.1.turn.into())];
        let sides = [self.get(before - 1), self.get(before + 2)];
        let turn_sides = [0, 1].map(|i| sides[i].map(|(frame, key)| (frame, near(key.turn, turns[i]))));
        let shifts = [from.1.shift.extend(0.0), to.1.shift.extend(0.0)];
        let shift_sides = sides.map(|s| s.map(|(frame, key)| (frame, key.shift.extend(0.0))));
        let mix = |values: [Vec4; 2], sides: [Option<(f32, Vec4)>; 2]| {
            let (start, end) = ((from.0, values[0]), (to.0, values[1]));
            let length = to.0 - from.0;
            let speeds = [speed(sides[0], start, Some(end)), speed(Some(start), end, sides[1])];
            hermite(values, speeds.map(|s| s * length), part)
        };
        let turn = Quat::from_vec4(mix(turns, turn_sides)).normalize();
        (turn, mix(shifts, shift_sides).truncate())
    }
}

/// Speed at a key: none at a turning point, and otherwise so that the curve stays between
/// the keys (Fritsch and Carlson).
fn speed(before: Option<(f32, Vec4)>, at: (f32, Vec4), after: Option<(f32, Vec4)>) -> Vec4 {
    let (Some(before), Some(after)) = (before, after) else { return Vec4::ZERO };
    let (left, right) = (at.0 - before.0, after.0 - at.0);
    if left <= 0.0 || right <= 0.0 {
        return Vec4::ZERO;
    }
    let (a, b) = ((at.1 - before.1) / left, (after.1 - at.1) / right);
    let (wide, narrow) = (2.0 * right + left, right + 2.0 * left);
    Vec4::from_array(std::array::from_fn(|i| {
        if a[i] * b[i] <= 0.0 { 0.0 } else { (wide + narrow) / (wide / a[i] + narrow / b[i]) }
    }))
}

fn hermite(values: [Vec4; 2], speeds: [Vec4; 2], t: f32) -> Vec4 {
    let (t2, t3) = (t * t, t * t * t);
    let end = 3.0 * t2 - 2.0 * t3;
    values[0] * (1.0 - end) + values[1] * end + speeds[0] * (t3 - 2.0 * t2 + t) + speeds[1] * (t3 - t2)
}
