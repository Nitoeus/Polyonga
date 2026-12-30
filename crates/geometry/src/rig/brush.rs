//! Brushes that change how much bones move the surface. They work on the whole model at
//! rest, so that a stroke can go from one part to the next and to the other side.

use super::carry::{TINY, mix};
use super::skin::{Part, Skin, WeightSpot};
use super::weights::{Influences, MAX_BONES, Weights, normalize, share_of};
use crate::Mesh;
use glam::{FloatExt, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightTool {
    #[default]
    Add,
    Subtract,
    /// Makes neighbors alike, for all bones at once.
    Smooth,
}

impl WeightTool {
    pub const ALL: [Self; 3] = [Self::Add, Self::Subtract, Self::Smooth];

    pub fn kind(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Smooth => "smooth",
        }
    }
}

/// The painted bone, by its place in the skeleton.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightTarget {
    pub bone: u16,
    /// Gets what the bone loses where it was the only one.
    pub rest: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightBrush {
    pub tool: WeightTool,
    pub target: WeightTarget,
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// Part of the radius over which the edge fades out, from 0 to 1.
    pub softness: f32,
    /// Where the middle is on the x axis, and the bone on the other side of it.
    pub mirror: Option<(f32, WeightTarget)>,
}

impl WeightBrush {
    fn fade(&self, distance: f32) -> f32 {
        let part = (1.0 - distance / self.radius) / self.softness.max(1e-3);
        let part = part.clamp(0.0, 1.0);
        part * part * (3.0 - 2.0 * part) * self.strength
    }
}

/// Points that a brush reaches, with its strength there.
type Reach = Vec<(u32, f32)>;

pub struct WeightPainter {
    skin: Skin,
    weights: Vec<Influences>,
    /// Weights before the stroke.
    before: Vec<Influences>,
    /// How much of the stroke every point got, on this and on the other side.
    reached: [Vec<f32>; 2],
    /// Way of the smoothing brush since it last did something.
    way: f32,
    changed: Vec<bool>,
}

impl WeightPainter {
    /// Parts of the model, all in the space of the skeleton in meters.
    pub fn new(parts: Vec<(Mesh, &Weights)>) -> Self {
        let weights: Vec<Influences> = parts.iter().flat_map(|p| p.1.0.iter().copied()).collect();
        let skin = Skin::new(parts.into_iter().map(|p| p.0));
        let changed = vec![false; weights.len()];
        Self { skin, weights, before: Vec::new(), reached: Default::default(), way: 0.0, changed }
    }

    pub fn weights(&self, part: usize) -> Weights {
        let points = &self.skin.first[self.skin.parts[part].points.clone()];
        Weights(points.iter().map(|&v| self.weights[v as usize]).collect())
    }

    /// How much a bone moves a point of a part.
    pub fn share(&self, part: usize, point: u32, bone: u16) -> f32 {
        let point = self.skin.first[self.skin.parts[part].points.start + point as usize];
        share_of(&self.weights[point as usize], bone)
    }

    /// A place on a face of a part, from shares of its corners.
    pub fn spot(&self, part: usize, face: usize, corners: [(u32, f32); 3]) -> WeightSpot {
        self.skin.spot(part, face, corners)
    }

    pub fn closest(&self, point: Vec3) -> Option<WeightSpot> {
        self.skin.closest(point)
    }

    /// Begins a stroke. A stroke adds its strength only once wherever it goes.
    pub fn begin(&mut self) {
        self.before.clone_from(&self.weights);
        self.reached = [vec![0.0; self.weights.len()], vec![0.0; self.weights.len()]];
        self.way = 0.0;
    }

    /// Goes on from one place to another one. Both are the same for a single touch.
    pub fn stroke(&mut self, brush: &WeightBrush, from: &WeightSpot, to: &WeightSpot) {
        if self.before.is_empty() {
            self.begin();
        }
        if brush.tool == WeightTool::Smooth {
            self.smooth(brush, from, to);
            return;
        }
        self.shift(brush, 0, from, to);
        if let Some([from, to]) = self.mirrored(brush, from, to) {
            // A bone in the middle is its own twin and must not get everything twice.
            let is_same = brush.mirror.is_some_and(|m| m.1 == brush.target);
            self.shift(brush, usize::from(!is_same), &from, &to);
        }
    }

    fn mirrored(&self, brush: &WeightBrush, from: &WeightSpot, to: &WeightSpot) -> Option<[WeightSpot; 2]> {
        let (middle, _) = brush.mirror?;
        let other = |spot: &WeightSpot| {
            let place = spot.place.with_x(2.0 * middle - spot.place.x);
            // Without another side there is nothing to paint.
            self.closest(place).filter(|found| found.place.distance(place) <= brush.radius)
        };
        let to = other(to)?;
        Some([other(from).unwrap_or(to), to])
    }

    fn near(&mut self, brush: &WeightBrush, from: &WeightSpot, to: &WeightSpot) -> Reach {
        let mut points = self.skin.near(from, to, brush.radius);
        points.iter_mut().for_each(|p| p.1 = brush.fade(p.1));
        points
    }

    fn shift(&mut self, brush: &WeightBrush, side: usize, from: &WeightSpot, to: &WeightSpot) {
        for (v, part) in self.near(brush, from, to) {
            let v = v as usize;
            if part <= self.reached[side][v] {
                continue;
            }
            self.reached[side][v] = part;
            let [here, there] = [self.reached[0][v], self.reached[1][v]];
            let start = &self.before[v];
            let own = |shares: &Influences| move_share(shares, brush.tool, brush.target, here);
            let shares = match brush.mirror {
                // Neither side comes last near the middle.
                Some((_, twin)) if there > 0.0 => {
                    let other = |shares: &Influences| move_share(shares, brush.tool, twin, there);
                    mix([(&other(&own(start)), 0.5), (&own(&other(start)), 0.5)])
                }
                _ => own(start),
            };
            self.set(v, shares);
        }
    }

    fn set(&mut self, point: usize, shares: Influences) {
        if self.weights[point] != shares {
            self.weights[point] = shares;
            self.changed[point] = true;
        }
    }

    /// Works in steps along the way, so that slow and fast strokes do the same.
    fn smooth(&mut self, brush: &WeightBrush, from: &WeightSpot, to: &WeightSpot) {
        let step = brush.radius * 0.25;
        let length = from.place.distance(to.place);
        self.way += length;
        let count = if length == 0.0 { 1 } else { ((self.way / step) as usize).min(256) };
        self.way = if length == 0.0 { 0.0 } else { self.way % step };
        for i in 1..=count {
            let place = from.place.lerp(to.place, i as f32 / count as f32);
            let at = WeightSpot { place, ..if i * 2 <= count { *from } else { *to } };
            let mut points = self.near(brush, &at, &at);
            if let Some([_, other]) = self.mirrored(brush, &at, &at) {
                points.extend(self.near(brush, &other, &other));
                points.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
                points.dedup_by_key(|p| p.0);
            }
            let smoothed: Vec<_> = points.iter().map(|&(v, part)| (v, self.blurred(v as usize, part))).collect();
            smoothed.into_iter().for_each(|(v, shares)| self.set(v as usize, shares));
        }
    }

    /// The shares of a point, partly replaced by the average around it.
    fn blurred(&self, point: usize, part: f32) -> Influences {
        let around = self.skin.around(point);
        if around.is_empty() {
            return self.weights[point];
        }
        let each = part / around.len() as f32;
        let neighbors = around.iter().map(|&v| (&self.weights[v as usize], each));
        mix(neighbors.chain([(&self.weights[point], 1.0 - part)]))
    }

    /// Faces of every part that changed since the last call.
    pub fn take_changes(&mut self) -> Vec<(usize, Vec<u32>)> {
        let is_changed = |v: &u32| self.changed[self.skin.first[*v as usize] as usize];
        let faces = |part: &Part| {
            let faces = self.skin.mesh.faces[part.faces.clone()].iter().enumerate();
            faces.filter(|(_, f)| f.verts.iter().any(is_changed)).map(|(i, _)| i as u32).collect::<Vec<_>>()
        };
        let has_changes = |part: &Part| self.changed[part.points.clone()].contains(&true);
        let parts = self.skin.parts.iter().enumerate().filter(|(_, p)| has_changes(p));
        let out = parts.map(|(i, part)| (i, faces(part))).collect();
        self.changed.fill(false);
        out
    }

    /// Ends the stroke. Returns the parts that it changed.
    pub fn finish(&mut self) -> Vec<usize> {
        let before = std::mem::take(&mut self.before);
        self.reached = Default::default();
        if before.is_empty() {
            return Vec::new();
        }
        let is_changed = |p: &Part| before[p.points.clone()] != self.weights[p.points.clone()];
        self.skin.parts.iter().enumerate().filter(|(_, p)| is_changed(p)).map(|(i, _)| i).collect()
    }
}
/// Gives a bone more or less of a point. The other bones share the rest as before.
fn move_share(shares: &Influences, tool: WeightTool, target: WeightTarget, part: f32) -> Influences {
    if part <= 0.0 {
        return *shares;
    }
    let own = share_of(shares, target.bone);
    let wanted = if tool == WeightTool::Add { own.lerp(1.0, part) } else { own * (1.0 - part) };
    let mut others: Vec<_> = shares.iter().copied().filter(|s| s.0 != target.bone && s.1 > 0.0).collect();
    if others.is_empty() {
        match target.rest.filter(|_| wanted < 1.0) {
            Some(rest) => others.push((rest, 1.0)),
            None => return *shares,
        }
    }
    // Sorted already, so the smallest one makes room.
    others.truncate(MAX_BONES - 1);
    let sum: f32 = others.iter().map(|s| s.1).sum();
    others.iter_mut().for_each(|s| s.1 *= (1.0 - wanted) / sum);
    others.push((target.bone, wanted));
    others.retain(|s| s.1 > 0.0);
    normalize(others, TINY)
}
