//! Puts linked copies of objects along a line, such as fences, rails or rows of trees.

use crate::document::Document;
use crate::eval::Evaluator;
use crate::object::ObjectId;
use crate::row::Row;
use crate::scatter::MOST_COPIES;
use glam::{Mat4, Quat, Vec3};
use polyonga_geometry::Bounds;
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

/// Smallest distance between copies in meters.
pub const LEAST_SPACING: f32 = 0.01;
/// Parts whose direction is looked at.
const MOST_TURNS: usize = 64;
/// Straight pieces that a curve between two clicks consists of.
const CURVE: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Along {
    /// Distance between copies in meters, measured along the line.
    pub spacing: f32,
    /// Copies turn with the line.
    pub turns: bool,
    /// The line has curves instead of corners.
    #[serde(rename = "round")]
    pub is_round: bool,
    /// Quarter turns of every copy.
    #[serde(default)]
    pub quarters: u8,
}

/// A box around objects that stands on its bottom and is turned around the vertical axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Frame {
    turn: f32,
    /// The middle of its bottom, which touches the line.
    foot: Vec3,
    size: Vec3,
}

impl Frame {
    fn new(points: &[Vec3], turn: f32) -> Self {
        let turned = Quat::from_rotation_y(-turn);
        let bounds = Bounds::from_points(points.iter().map(|&p| turned * p));
        let foot = turned.inverse() * bounds.center().with_y(bounds.min.y);
        Self { turn, foot, size: bounds.size() }
    }

    fn is_sound(&self) -> bool {
        self.turn.is_finite() && self.foot.is_finite() && self.size.is_finite() && self.size.min_element() >= 0.0
    }

    fn area(&self) -> f32 {
        self.size.x * self.size.z
    }

    fn is_deep(&self) -> bool {
        self.size.z > self.size.x * 1.01
    }

    fn long(&self) -> f32 {
        self.size.x.max(self.size.z)
    }
}

/// How far an object is turned around the vertical axis, less than an eighth to either side.
fn turn_of(world: Mat4) -> f32 {
    let (x, z) = (world.x_axis, world.z_axis);
    let is_lying = x.x.hypot(x.z) > x.y.abs();
    let turn = if is_lying { (-x.z).atan2(x.x) } else { z.x.atan2(z.z) };
    turn - (turn / FRAC_PI_2).round() * FRAC_PI_2
}

/// What is put along the line. Several objects stay together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    /// Empty for rows, which know their copies.
    #[serde(skip)]
    ids: Vec<ObjectId>,
    /// Where each of the objects stands.
    pub(crate) worlds: Vec<Mat4>,
    /// The objects as they stand in the world.
    still: Frame,
    /// Turned with them, when they stand at an angle.
    aligned: Frame,
}

impl Unit {
    pub(crate) fn without_ids(&self) -> Self {
        Self { ids: Vec::new(), ..self.clone() }
    }

    pub(crate) fn is_sound(&self) -> bool {
        self.still.is_sound() && self.aligned.is_sound() && self.worlds.iter().all(|w| w.is_finite())
    }

    /// Matrix of a copy of one of the objects at a place of the line.
    pub(crate) fn stand(&self, how: &Along, object: usize, (point, turn): (Vec3, f32)) -> Mat4 {
        let frame = self.frame(how);
        let to_foot = Mat4::from_rotation_y(-frame.turn) * Mat4::from_translation(-frame.foot);
        Mat4::from_rotation_translation(Quat::from_rotation_y(turn), point) * to_foot * self.worlds[object]
    }

    /// Copies that do not turn with the line keep the turn of the objects.
    fn frame(&self, how: &Along) -> &Frame {
        if how.turns { &self.aligned } else { &self.still }
    }

    /// Length along the line in meters. The long side follows it, unless copies are turned by
    /// a quarter.
    pub fn length(&self, how: &Along) -> f32 {
        let frame = self.frame(how);
        if how.quarters.is_multiple_of(2) || frame.long() <= frame.size.x.min(frame.size.z) * 1.01 {
            frame.long()
        } else {
            frame.size.x.min(frame.size.z)
        }
    }

    /// Distance with which copies touch each other.
    pub fn touching(&self, how: &Along) -> f32 {
        self.length(how).max(0.05)
    }

    /// Settings to begin with.
    pub fn usual(&self) -> Along {
        let how = Along { spacing: 0.0, turns: true, is_round: true, quarters: 0 };
        Along { spacing: self.touching(&how), ..how }
    }

    /// Largest distance that makes sense for objects of this size.
    pub fn most_spacing(&self) -> f32 {
        (self.still.long() * 4.0).clamp(20.0, 1000.0)
    }
}

impl Evaluator {
    /// Objects as they are put along a line; `None` when there is nothing to see of them.
    pub fn unit(&mut self, doc: &Document, ids: &[ObjectId]) -> Option<Unit> {
        let ids: Vec<ObjectId> = self.boxes(doc, ids).into_iter().map(|(id, _)| id).collect();
        let below = doc.subtrees(&ids);
        let scene = self.scene(doc);
        let parts = scene.iter().filter(|i| below.contains(&i.id) && (!i.is_operand || ids.contains(&i.id)));
        let points = parts.clone().flat_map(|i| i.mesh.mesh.positions.iter().map(|&p| i.world.transform_point3(p)));
        let points: Vec<Vec3> = points.collect();
        if points.is_empty() {
            return None;
        }
        let still = Frame::new(&points, 0.0);
        // The direction of a part only counts when everything else follows it as well.
        let own = ids.iter().map(|&id| (turn_of(doc.world_matrix(id)), 0.99));
        let parts = parts.take(MOST_TURNS).map(|i| (turn_of(i.world), 0.7));
        let frames = own.chain(parts).map(|(turn, limit)| (Frame::new(&points, turn), limit));
        let better = frames.filter(|(frame, limit)| frame.area() < still.area() * limit);
        let best = better.min_by(|a, b| a.0.area().total_cmp(&b.0.area()));
        let worlds = ids.iter().map(|&id| doc.world_matrix(id)).collect();
        Some(Unit { ids, worlds, still, aligned: best.map_or(still, |(frame, _)| frame) })
    }
}

/// A line through clicked places.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pub points: Vec<Vec3>,
    /// Way from the start to each point.
    ways: Vec<f32>,
}

impl Path {
    pub fn new(clicked: &[Vec3], is_round: bool) -> Self {
        let mut clicked = clicked.to_vec();
        clicked.dedup_by(|a, b| a.distance(*b) < 1e-3);
        let points = if is_round && clicked.len() > 2 { curve(&clicked) } else { clicked };
        let mut way = 0.0;
        let ways = (0..points.len()).map(|i| {
            way += if i > 0 { points[i].distance(points[i - 1]) } else { 0.0 };
            way
        });
        Self { ways: ways.collect(), points }
    }

    pub fn length(&self) -> f32 {
        self.ways.last().copied().unwrap_or(0.0)
    }

    /// Whether the line ends where it began.
    fn is_closed(&self) -> bool {
        self.points.len() > 2 && self.points[0].distance(self.points[self.points.len() - 1]) < 1e-3
    }

    /// Real length of a meter of the line when `space` leads to the world, which may be
    /// stretched in one direction only.
    pub fn scale(&self, space: &Mat4) -> f32 {
        let world: Vec<Vec3> = self.points.iter().map(|&p| space.transform_point3(p)).collect();
        let length: f32 = world.windows(2).map(|w| w[0].distance(w[1])).sum();
        let is_line = self.length() > 1e-3;
        let scale = if is_line { length / self.length() } else { space.determinant().abs().cbrt() };
        scale.max(1e-6)
    }

    /// The point after a way from the start.
    fn at(&self, way: f32) -> Vec3 {
        let next = self.ways.partition_point(|&w| w < way).clamp(1, self.points.len() - 1);
        let (from, to) = (self.ways[next - 1], self.ways[next]);
        self.points[next - 1].lerp(self.points[next], ((way - from) / (to - from).max(1e-6)).clamp(0.0, 1.0))
    }
}

/// A curve through all points that does not swing out between close ones (centripetal
/// Catmull-Rom).
fn curve(points: &[Vec3]) -> Vec<Vec3> {
    let last = points.len() - 1;
    let mut out = vec![points[0]];
    for i in 0..last {
        let (b, c) = (points[i], points[i + 1]);
        let a = if i > 0 { points[i - 1] } else { b * 2.0 - c };
        let d = if i + 2 <= last { points[i + 2] } else { c * 2.0 - b };
        let knot = |from: Vec3, to: Vec3| from.distance(to).sqrt().max(1e-3);
        let t1 = knot(a, b);
        let t2 = t1 + knot(b, c);
        let t3 = t2 + knot(c, d);
        for step in 1..=CURVE {
            let t = t1 + (t2 - t1) * step as f32 / CURVE as f32;
            let mix = |p: Vec3, q: Vec3, from: f32, to: f32| p.lerp(q, (t - from) / (to - from));
            let (ab, bc, cd) = (mix(a, b, 0.0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
            out.push(mix(mix(ab, bc, 0.0, t2), mix(bc, cd, t1, t3), t1, t2));
        }
    }
    out
}

impl Along {
    /// Places for copies with their turn around the vertical axis. One more than allowed when
    /// there are too many.
    pub fn places(&self, unit: &Unit, path: &Path) -> Vec<(Vec3, f32)> {
        let (length, piece) = (path.length(), unit.length(self));
        let step = self.spacing.max(LEAST_SPACING);
        if path.points.len() < 2 || length < 1e-3 {
            return Vec::new();
        }
        // Rounding must not take the last one away.
        let steps = (length / step + 1e-3).floor() as usize;
        // Pieces that touch, such as of a fence, begin at the start and end at the end.
        // Others stand on the start.
        let is_chain = step <= piece * 1.05;
        // On a line that goes all around, the last one would stand in the first one.
        let rest = length - steps as f32 * step;
        let is_double = !is_chain && steps > 0 && path.is_closed() && rest < piece.max(step * 0.5);
        let count = if is_chain { steps.max(1) } else { steps + usize::from(!is_double) };
        let mut turn = 0.0;
        let place = |i: usize| {
            let way = i as f32 * step;
            let (from, to) = if is_chain {
                (path.at(way), path.at(way + step))
            } else {
                (path.at(way - step * 0.05), path.at(way + step * 0.05))
            };
            let toward = to - from;
            if self.turns && toward.with_y(0.0).length_squared() > 1e-10 {
                turn = if unit.frame(self).is_deep() { toward.x.atan2(toward.z) } else { (-toward.z).atan2(toward.x) };
            }
            let point = if is_chain { from.midpoint(to) } else { path.at(way) };
            (point, turn + f32::from(self.quarters % 4) * FRAC_PI_2)
        };
        (0..count.min(MOST_COPIES + 1)).map(place).collect()
    }

    /// The same, or an error when there are none or too many.
    pub(crate) fn checked_places(&self, unit: &Unit, path: &Path) -> Result<Vec<(Vec3, f32)>, String> {
        let places = self.places(unit, path);
        if places.is_empty() {
            return Err("a line needs at least two places".into());
        }
        if places.len() > MOST_COPIES {
            return Err("this line would get too many copies; use a larger distance".into());
        }
        Ok(places)
    }
}

impl Document {
    /// Puts linked copies along a line through `clicked`. Returns the new group that holds them.
    pub fn along(&mut self, unit: &Unit, clicked: &[Vec3], how: &Along, name: &str) -> Result<ObjectId, String> {
        let places = how.checked_places(unit, &Path::new(clicked, how.is_round))?;
        let sources = self.copy_sources(&unit.ids, places.len())?;
        let points: Vec<Vec3> = places.iter().map(|p| p.0).collect();
        let group = self.add_copy_group(&points, name)?;
        for place in places {
            for (i, (parts, _)) in sources.iter().enumerate() {
                let id = self.add_copy(parts, group)?;
                self.set_world_matrix(id, unit.stand(how, i, place))?;
            }
        }
        let copies = self.children(Some(group)).map(|o| o.id).collect();
        let to_group = self.world_matrix(group).inverse();
        let points = clicked.iter().map(|&p| to_group.transform_point3(p)).collect();
        let links = sources.iter().filter_map(|(parts, _)| parts[0].link).collect();
        self.get_mut(group)?.row = Some(Arc::new(Row::new(points, *how, unit, links, copies)));
        Ok(group)
    }
}
