//! One value of a node that an animation changes.

use super::file::{File, Result, damaged};
use super::format::Sampler;
use super::tree::Pose;
use glam::{Quat, Vec3, Vec4};
use std::ops::{Add, Mul};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Shift,
    Turn,
    Size,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Line,
    Step,
    /// Every key also has the speeds before and after it.
    Curve,
}

/// The moments of some keys, and how values go from one to the next.
pub struct Line {
    way: Way,
    pub times: Vec<f32>,
}

/// Where a moment is between the keys.
enum Spot {
    At(usize),
    /// Key before it, part of the way to the next one and the seconds between them.
    After(usize, f32, f32),
}

impl Line {
    pub fn read(file: &File, sampler: &Sampler) -> Result<Self> {
        let times = file.numbers(sampler.input, &[("SCALAR", 1)])?;
        let way = match sampler.interpolation.as_str() {
            "STEP" => Way::Step,
            "CUBICSPLINE" => Way::Curve,
            _ => Way::Line,
        };
        if times.is_empty() || !times.is_sorted() {
            return Err(damaged("an animation is not complete"));
        }
        Ok(Self { way, times })
    }

    /// Number of values that belong to the keys.
    pub fn size(&self) -> usize {
        self.times.len() * if self.way == Way::Curve { 3 } else { 1 }
    }

    fn spot(&self, seconds: f32) -> Spot {
        let next = self.times.partition_point(|&t| t <= seconds);
        if next == 0 || next == self.times.len() || self.way == Way::Step {
            return Spot::At(next.saturating_sub(1));
        }
        let length = self.times[next] - self.times[next - 1];
        Spot::After(next - 1, (seconds - self.times[next - 1]) / length, length)
    }

    /// The value at a moment. `value` finds those that belong to the keys by their number.
    pub fn at<T: Mul<f32, Output = T> + Add<Output = T>>(&self, seconds: f32, value: impl Fn(usize) -> T) -> T {
        let is_curve = self.way == Way::Curve;
        let key = |i: usize| value(if is_curve { i * 3 + 1 } else { i });
        let (from, t, length) = match self.spot(seconds) {
            Spot::At(i) => return key(i),
            Spot::After(from, part, length) => (from, part, length),
        };
        let (a, b) = (key(from), key(from + 1));
        if !is_curve {
            return a * (1.0 - t) + b * t;
        }
        let (t2, t3) = (t * t, t * t * t);
        let end = 3.0 * t2 - 2.0 * t3;
        let speeds = value(from * 3 + 2) * ((t3 - 2.0 * t2 + t) * length) + value(from * 3 + 3) * ((t3 - t2) * length);
        a * (1.0 - end) + b * end + speeds
    }
}

pub struct Movement {
    pub kind: Kind,
    pub line: Line,
    values: Vec<Vec4>,
}

impl Movement {
    pub fn read(file: &File, sampler: &Sampler, kind: Kind) -> Result<Self> {
        let line = Line::read(file, sampler)?;
        let parts = if kind == Kind::Turn { ("VEC4", 4) } else { ("VEC3", 3) };
        let numbers = file.numbers(sampler.output, &[parts])?;
        let one = |v: &[f32]| Vec4::new(v[0], v[1], v[2], v.get(3).copied().unwrap_or(0.0));
        let values: Vec<Vec4> = numbers.chunks_exact(parts.1).map(one).collect();
        if values.len() < line.size() {
            return Err(damaged("an animation is not complete"));
        }
        Ok(Self { kind, line, values })
    }

    /// Changes the place of a node to what it is at a moment.
    pub fn apply(&self, seconds: f32, pose: &mut Pose) {
        let value = self.at(seconds);
        match self.kind {
            Kind::Shift => pose.shift = value.truncate(),
            Kind::Size => pose.size = value.truncate(),
            Kind::Turn => pose.turn = turn(value),
        }
    }

    fn at(&self, seconds: f32) -> Vec4 {
        if self.kind == Kind::Turn
            && self.line.way == Way::Line
            && let Spot::After(from, part, _) = self.line.spot(seconds)
        {
            return turn(self.values[from]).slerp(turn(self.values[from + 1]), part).into();
        }
        self.line.at(seconds, |i| self.values[i])
    }
}

fn turn(value: Vec4) -> Quat {
    value.try_normalize().map_or(Quat::IDENTITY, Quat::from_vec4)
}

/// How far two rotations and places are apart, where 1 cannot be seen yet.
pub fn distance(a: (Quat, Vec3), b: (Quat, Vec3)) -> f32 {
    use crate::curve::{SHIFT_ERROR, TURN_ERROR};
    let near = if a.0.dot(b.0) < 0.0 { -b.0 } else { b.0 };
    let turn = (Vec4::from(a.0) - Vec4::from(near)).length() * 2.0;
    (turn / TURN_ERROR).max(a.1.distance(b.1) / SHIFT_ERROR)
}
