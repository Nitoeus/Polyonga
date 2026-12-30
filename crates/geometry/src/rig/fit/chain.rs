//! A row of bones, for robot arms, snakes, ropes and plants.

use super::{Body, Builder, NewBone, average};
use glam::Vec3;

pub fn fit(body: &Body, count: usize) -> Vec<NewBone> {
    let size = body.bounds.size();
    // Things that stand upright count as tall even when they are a little wider.
    let axis = if size.y * 1.1 >= size.max_element() { 1 } else { size.max_position() };
    let shift = Vec3::X * body.middle;
    let (min, max) = (body.bounds.min - shift, body.bounds.max - shift);
    let place = |i: usize| {
        let t = i as f32 / count as f32;
        let at = min[axis] + (max[axis] - min[axis]) * t;
        let width = size[axis] * 0.25 / count as f32 + body.cell;
        let near = body.points.iter().filter(|p| (p[axis] - at).abs() < width).copied();
        let mut place = average(near).unwrap_or((min + max) * 0.5);
        place[axis] = at;
        place
    };
    let mut out = Builder::new(body);
    let mut parent = None;
    for i in 0..count {
        parent = Some(out.add(&format!("bone_{}", i + 1), parent, place(i), place(i + 1)));
    }
    // The last two bones reach for things together.
    if let [.., _, last] = &mut out.bones[..] {
        last.bend = Some(if axis == 2 { Vec3::Y } else { Vec3::Z });
    }
    out.bones
}
