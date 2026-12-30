//! One value of a node that an animation changes.

use super::file::{File, Result, damaged};
use super::format::Sampler;
use super::tree::Pose;
use glam::{Quat, Vec3, Vec4};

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

pub struct Movement {
    kind: Kind,
    way: Way,
    pub times: Vec<f32>,
    values: Vec<Vec4>,
}

impl Movement {
    pub fn read(file: &File, sampler: &Sampler, kind: Kind) -> Result<Self> {
        let times = file.numbers(sampler.input, &[("SCALAR", 1)])?;
        let parts = if kind == Kind::Turn { ("VEC4", 4) } else { ("VEC3", 3) };
        let numbers = file.numbers(sampler.output, &[parts])?;
        let way = match sampler.interpolation.as_str() {
            "STEP" => Way::Step,
            "CUBICSPLINE" => Way::Curve,
            _ => Way::Line,
        };
        let one = |v: &[f32]| Vec4::new(v[0], v[1], v[2], v.get(3).copied().unwrap_or(0.0));
        let values: Vec<Vec4> = numbers.chunks_exact(parts.1).map(one).collect();
        let each = if way == Way::Curve { 3 } else { 1 };
        if times.is_empty() || !times.is_sorted() || values.len() < times.len() * each {
            return Err(damaged("an animation is not complete"));
        }
        Ok(Self { kind, way, times, values })
    }

    /// Changes the place of a node to what it is at a moment.
    pub fn apply(&self, seconds: f32, pose: &mut Pose) {
        let value = self.at(seconds);
        match self.kind {
            Kind::Shift => pose.shift = value.truncate(),
            Kind::Size => pose.size = value.truncate(),
            Kind::Turn => {
                pose.turn = value.try_normalize().map_or(Quat::IDENTITY, Quat::from_vec4);
            }
        }
    }

    fn at(&self, seconds: f32) -> Vec4 {
        let next = self.times.partition_point(|&t| t <= seconds);
        let key = |i: usize| if self.way == Way::Curve { self.values[i * 3 + 1] } else { self.values[i] };
        if next == 0 {
            return key(0);
        }
        if next == self.times.len() || self.way == Way::Step {
            return key(next - 1);
        }
        let (from, to) = (next - 1, next);
        let length = self.times[to] - self.times[from];
        let part = (seconds - self.times[from]) / length;
        let (a, b) = (key(from), key(to));
        if self.way == Way::Curve {
            let speeds = [self.values[from * 3 + 2] * length, self.values[to * 3] * length];
            return hermite([a, b], speeds, part);
        }
        if self.kind == Kind::Turn {
            let turn = |v: Vec4| v.try_normalize().map_or(Quat::IDENTITY, Quat::from_vec4);
            return turn(a).slerp(turn(b), part).into();
        }
        a.lerp(b, part)
    }
}

fn hermite(values: [Vec4; 2], speeds: [Vec4; 2], t: f32) -> Vec4 {
    let (t2, t3) = (t * t, t * t * t);
    let end = 3.0 * t2 - 2.0 * t3;
    values[0] * (1.0 - end) + values[1] * end + speeds[0] * (t3 - 2.0 * t2 + t) + speeds[1] * (t3 - t2)
}

/// How far two rotations and places are apart, where 1 cannot be seen yet.
pub fn distance(a: (Quat, Vec3), b: (Quat, Vec3)) -> f32 {
    use crate::curve::{SHIFT_ERROR, TURN_ERROR};
    let near = if a.0.dot(b.0) < 0.0 { -b.0 } else { b.0 };
    let turn = (Vec4::from(a.0) - Vec4::from(near)).length() * 2.0;
    (turn / TURN_ERROR).max(a.1.distance(b.1) / SHIFT_ERROR)
}
