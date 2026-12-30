//! Movements that are measured at many moments, and the few keys that are needed for them.

use glam::{Quat, Vec3, Vec4};

/// How far a rotation may be off, about 0.05 degrees.
pub const TURN_ERROR: f32 = 1e-3;
/// How far a place may be off in meters.
pub const SHIFT_ERROR: f32 = 1e-4;

/// Values at moments of a clip.
pub type Curve<T> = Vec<(f32, T)>;

/// Keys that a curve needs so that straight ways between them stay close to it. The first
/// and the last one are always among them. `error` is above one for too large mistakes.
pub fn needed<T: Copy>(curve: &[(f32, T)], error: impl Fn([T; 2], f32, T) -> f32) -> Vec<usize> {
    let last = curve.len() - 1;
    let mut out = vec![0, last];
    let mut open = vec![(0, last)];
    while let Some((from, to)) = open.pop() {
        let (start, end) = (curve[from], curve[to]);
        let miss = |i: usize| {
            let part = (curve[i].0 - start.0) / (end.0 - start.0);
            (i, error([start.1, end.1], part, curve[i].1))
        };
        let worst = (from + 1..to).map(miss).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = worst.filter(|w| w.1 > 1.0) {
            out.push(i);
            open.extend([(from, i), (i, to)]);
        }
    }
    out.sort_unstable();
    out
}

pub fn turn_error([a, b]: [Quat; 2], part: f32, wanted: Quat) -> f32 {
    if a.dot(b) < 0.0 {
        return f32::INFINITY;
    }
    // Programs turn in one of these two ways.
    let off = |turn: Quat| (Vec4::from(turn) - Vec4::from(wanted)).length() * 2.0;
    off(a.slerp(b, part)).max(off(a.lerp(b, part))) / TURN_ERROR
}

pub fn shift_error([a, b]: [Vec3; 2], part: f32, wanted: Vec3) -> f32 {
    a.lerp(b, part).distance(wanted) / SHIFT_ERROR
}
