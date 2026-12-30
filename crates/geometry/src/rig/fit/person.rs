//! Two legs, two arms and a head.

use super::{Body, Builder, NewBone, Row, average, farthest, folded, slice};
use glam::{FloatExt, Vec3, vec3};

pub fn fit(body: &Body) -> Vec<NewBone> {
    let (height, floor, cell) = (body.height(), body.floor(), body.cell);
    let rows = body.rows();
    let neck = neck(body, &rows);
    let crotch = crotch(body, &rows).min(neck - height * 0.12);
    let trunk = neck - crotch;
    // Depth of the body at a height.
    let depth = |y: f32| {
        let near = |p: &&Vec3| p.x.abs() < height * 0.06 && (p.y - y).abs() < height * 0.04;
        average(body.points.iter().filter(near).copied()).map_or(body.bounds.center().z, |p| p.z)
    };
    let spine = |t: f32| vec3(0.0, crotch + trunk * t, depth(crotch + trunk * t));

    let mut out = Builder::new(body);
    let hips = out.add("hips", None, spine(0.1), spine(0.32));
    let low = out.add("spine", Some(hips), spine(0.32), spine(0.62));
    let base = spine(1.0) - Vec3::Y * height * 0.015;
    let chest = out.add("chest", Some(low), spine(0.62), base);
    let head_start = vec3(0.0, neck + height * 0.025, base.z);
    let top = out.add("neck", Some(chest), base, head_start);
    out.add("head", Some(top), head_start, vec3(0.0, body.bounds.max.y - cell, base.z));

    let arm = arm(body, &rows, crotch, neck);
    let start = vec3(arm[0].x * 0.25, arm[0].y.min(base.y), base.z.lerp(arm[0].z, 0.3));
    let places = [start, arm[0], arm[1], arm[2], arm[3]];
    out.limb(&["shoulder", "upper_arm", "lower_arm", "hand"], chest, &places, Some(("lower_arm", Vec3::NEG_Z)));

    // The feet are looked at on their own, because they reach forward.
    let long = crotch - floor;
    let outer = |p: &Vec3| rows.get(body.row_at(p.y)).map_or(f32::INFINITY, |r| (r.first_end() as f32 + 0.5) * cell);
    let leg: Vec<Vec3> = folded(&body.points).filter(|p| p.y < crotch && p.x <= outer(p)).collect();
    let part = |from: f32, to: f32| {
        let is_in = |p: &&Vec3| (floor + long * from..=floor + long * to).contains(&p.y);
        average(leg.iter().filter(is_in).copied())
    };
    let shin = part(0.2, 0.6).unwrap_or(vec3(height * 0.08, floor + long * 0.4, body.bounds.center().z));
    let thigh = part(0.6, 0.95).unwrap_or(shin);
    let ankle = floor + (height * 0.06).min(long * 0.25);
    let foot = leg.iter().filter(|p| p.y <= ankle + cell);
    let toe = foot.map(|p| p.z).fold(shin.z + height * 0.05, f32::max) - cell;
    let places = [
        thigh.with_y(crotch + trunk * 0.06),
        ((shin + thigh) * 0.5).with_y(floor + long * 0.52),
        shin.with_y(ankle),
        vec3(shin.x, floor + (ankle - floor) * 0.3, toe),
    ];
    out.limb(&["upper_leg", "lower_leg", "foot"], hips, &places, Some(("lower_leg", Vec3::Z)));
    out.bones
}

/// The place with the most width both below and above it. The narrowest one could also be
/// an antenna.
fn neck(body: &Body, rows: &[Row]) -> f32 {
    let widths: Vec<usize> = rows.iter().map(Row::half_width).collect();
    let (from, to) = (rows.len() / 2, rows.len() * 9 / 10);
    let widest = |range: &[usize]| range.iter().copied().max().unwrap_or(0);
    let depth = |r: usize| widest(&widths[from..=r]).min(widest(&widths[r..])) - widths[r];
    let deepest = (from..to).rev().max_by_key(|&r| depth(r)).filter(|&r| depth(r) > 0);
    let share = deepest.map_or(0.8, |r| (r as f32 + 0.5) / rows.len() as f32);
    body.floor() + body.height() * share
}

/// Where the legs come together.
fn crotch(body: &Body, rows: &[Row]) -> f32 {
    let lowest = rows.len() / 10;
    let is_closed = |&r: &usize| rows[r..].iter().take(4).all(Row::has_middle);
    let first = (lowest..rows.len() * 2 / 3).find(is_closed);
    // Closed all the way down: a skirt, or legs that touch each other.
    let row = first.filter(|&r| r > lowest).unwrap_or(rows.len() * 47 / 100);
    body.floor() + row as f32 * body.cell
}

/// Shoulder, elbow, wrist and tip of the hand on the left side.
fn arm(body: &Body, rows: &[Row], crotch: f32, neck: f32) -> [Vec3; 4] {
    let (height, cell) = (body.height(), body.cell);
    let row = |y: f32| body.row_at(y).min(rows.len() - 1);
    let trunk = neck - crotch;
    let waist = row(crotch + trunk * 0.15)..=row(crotch + trunk * 0.8);
    let half = waist.map(|r| rows[r].half_width()).filter(|w| *w > 0).min().unwrap_or(0) as f32 * cell;
    let half = half.clamp(height * 0.04, height * 0.25);
    let start = vec3(half, neck - height * 0.07, body.bounds.center().z);
    let legs = |p: &Vec3| p.y < crotch && p.x <= (rows[row(p.y)].first_end() as f32 + 0.5) * cell;
    let is_arm = |p: &Vec3| p.x > half + cell && p.y < neck + height * 0.03 && !legs(p);
    let points: Vec<Vec3> = folded(&body.points).filter(is_arm).collect();
    let tip = farthest(&points, start).filter(|tip| tip.distance(start) > height * 0.15);
    let Some(tip) = tip else {
        // No arms: they hang down beside the body.
        return [0.0, 0.17, 0.32, 0.4].map(|down| start - Vec3::Y * height * down);
    };
    let along = |from: f32, to: f32| slice(&points, start, tip, from..=to);
    let line = |t: f32| start.lerp(tip, t);
    let shoulder = along(-0.1, 0.14).unwrap_or(line(0.05));
    [shoulder, along(0.42, 0.54).unwrap_or(line(0.48)), along(0.75, 0.83).unwrap_or(line(0.79)), tip]
}
