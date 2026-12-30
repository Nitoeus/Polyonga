//! Four legs, a head in front and maybe a tail.

use super::{Body, Builder, NewBone, average, farthest, folded, slice};
use glam::{FloatExt, Vec3, vec3};

pub fn fit(body: &Body) -> Vec<NewBone> {
    let (bounds, floor, cell) = (body.bounds, body.floor(), body.cell);
    let size = bounds.size();
    let center = bounds.center();
    // The trunk is what hangs in the middle, away from the head and the tail.
    let is_trunk = |p: &&Vec3| p.x.abs() < cell * 1.5 && (p.z - center.z).abs() < size.z * 0.12;
    let trunk = body.points.iter().filter(is_trunk).map(|p| p.y);
    let (mut belly, mut back) = trunk.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
    if belly > back || belly - floor < size.y * 0.08 {
        (belly, back) = (floor + size.y * 0.35, back.max(floor + size.y * 0.6));
    }
    let middle = (belly + back) * 0.5;
    let long = belly - floor;

    let legs: Vec<Vec3> = folded(&body.points).filter(|p| p.y < floor + long * 0.8).collect();
    let ends = legs.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.z), b.max(p.z)));
    let halfway = if ends.0 < ends.1 { (ends.0 + ends.1) * 0.5 } else { center.z };
    let leg = |is_front: bool| {
        let found = average(legs.iter().filter(|p| (p.z > halfway) == is_front && p.y > floor + long * 0.25).copied());
        let way = if is_front { 0.25 } else { -0.25 };
        found.unwrap_or(vec3(size.x * 0.25, floor, center.z + size.z * way))
    };
    let (front, hind) = (leg(true), leg(false));
    let at = |z: f32| vec3(0.0, middle, z);

    let mut out = Builder::new(body);
    let hips = out.add("hips", None, at(hind.z), at(hind.z.lerp(front.z, 0.35)));
    let spine = out.add("spine", Some(hips), at(hind.z.lerp(front.z, 0.35)), at(hind.z.lerp(front.z, 0.7)));
    let chest = out.add("chest", Some(spine), at(hind.z.lerp(front.z, 0.7)), at(front.z));

    let is_head = |p: &&Vec3| p.y > middle && p.z > halfway && (p.y > back + cell || p.z > front.z + size.z * 0.12);
    let head: Vec<Vec3> = body.points.iter().filter(is_head).copied().collect();
    let middle_of_head = average(head.iter().copied()).unwrap_or(vec3(0.0, back, bounds.max.z)).with_x(0.0);
    let start = at(front.z).lerp(middle_of_head, 0.65);
    let neck = out.add("neck", Some(chest), at(front.z), start);
    let nose = head.iter().map(|p| p.z).fold(middle_of_head.z + cell, f32::max);
    out.add("head", Some(neck), start, middle_of_head.with_z(nose));

    let behind: Vec<Vec3> = body.points.iter().filter(|p| p.z < hind.z && p.y > belly).copied().collect();
    let tail = farthest(&behind, at(hind.z));
    if let Some(tip) = tail.filter(|t| t.distance(at(hind.z)) > (front.z - hind.z).max(size.z * 0.2) * 0.45) {
        let place = |t: f32| slice(&behind, at(hind.z), tip, t - 0.06..=t + 0.06).unwrap_or(at(hind.z).lerp(tip, t));
        let places = [place(0.35), place(0.57), place(0.78), tip].map(|p| p.with_x(0.0));
        let mut parent = hips;
        for (i, ends) in places.windows(2).enumerate() {
            parent = out.add(&format!("tail_{}", i + 1), Some(parent), ends[0], ends[1]);
        }
    }

    // Front legs bend backward and hind legs forward.
    for (name, leg, parent, bend) in [("front", front, chest, Vec3::NEG_Z), ("hind", hind, hips, Vec3::Z)] {
        let foot = vec3(leg.x, floor + long * 0.05, leg.z + size.z * 0.06);
        let places = [
            leg.with_y(belly + (middle - belly) * 0.4),
            leg.with_y(floor + long * 0.55),
            leg.with_y(floor + long * 0.16),
            foot,
        ];
        let names = ["upper_leg", "lower_leg", "foot"].map(|part| format!("{name}_{part}"));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        out.limb(&names, parent, &places, Some((names[1], bend)));
    }
    out.bones
}
