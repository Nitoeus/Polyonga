//! The tightest shape without dents around points, for simple collisions in games.

use crate::Mesh;
use glam::{DVec3, Vec3};
use std::collections::HashMap;

/// Points closer to a side than this part of the size of everything lie on it.
const FLAT: f64 = 1e-5;
/// Shapes thinner than this part of their size have no inside.
const THIN: f64 = 1e-3;

struct Side {
    verts: [u32; 3],
    normal: DVec3,
    /// Points in front of this side. Each point waits at one side only.
    outside: Vec<u32>,
}

struct Hull {
    points: Vec<DVec3>,
    center: DVec3,
    /// Largest distance that still counts as none.
    flat: f64,
    /// Removed sides leave their place empty.
    sides: Vec<Option<Side>>,
    /// Side on the left of every edge.
    edges: HashMap<(u32, u32), usize>,
}

/// Wraps points into triangles with at most `most` corners. With more needed than that, the
/// ones that stand out least are left outside. `None` when the points are flat.
pub fn hull(points: &[Vec3], most: usize) -> Option<Mesh> {
    let points: Vec<DVec3> = points.iter().map(|p| p.as_dvec3()).collect();
    let low = points.iter().copied().reduce(DVec3::min)?;
    let high = points.iter().copied().reduce(DVec3::max)?;
    let size = (high - low).max_element();
    let mut hull =
        Hull { points, center: (low + high) / 2.0, flat: size * FLAT, sides: Vec::new(), edges: HashMap::new() };
    hull.begin(size * THIN)?;
    let mut corners = 4;
    while corners < most {
        let Some((side, point)) = hull.farthest() else { break };
        hull.add(side, point);
        corners += 1;
    }
    let mut mesh = Mesh { positions: hull.points.iter().map(|p| p.as_vec3()).collect(), ..Mesh::default() };
    hull.sides.iter().flatten().for_each(|s| mesh.push_face(s.verts, 0));
    mesh.drop_unused();
    Some(mesh)
}

impl Hull {
    fn at(&self, v: u32) -> DVec3 {
        self.points[v as usize]
    }

    /// The point with the largest value. Corners win over points between them.
    fn best(&self, points: impl Iterator<Item = u32>, value: impl Fn(DVec3) -> f64) -> Option<(f64, u32)> {
        let rate = |v: u32| (value(self.at(v)) + self.at(v).distance(self.center) * 1e-3, v);
        points.map(rate).max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Starts with four points that are far away from each other.
    fn begin(&mut self, thin: f64) -> Option<()> {
        let all = || 0..self.points.len() as u32;
        let far = |value: &dyn Fn(DVec3) -> f64| {
            let (_, v) = self.best(all(), value)?;
            (value(self.at(v)) > thin).then_some(v)
        };
        let a = self.best(all(), |p| p.distance(self.center))?.1;
        let b = far(&|p| p.distance(self.at(a)))?;
        let along = (self.at(b) - self.at(a)).normalize();
        let c = far(&|p| (p - self.at(a)).cross(along).length())?;
        let up = (self.at(b) - self.at(a)).cross(self.at(c) - self.at(a)).normalize();
        let d = far(&|p| (p - self.at(a)).dot(up).abs())?;
        // The other three points have to be seen from behind.
        let [b, c] = if (self.at(d) - self.at(a)).dot(up) > 0.0 { [c, b] } else { [b, c] };
        let waiting: Vec<u32> = all().collect();
        let new = [[a, b, c], [a, d, b], [b, d, c], [c, d, a]].map(|verts| self.push(verts));
        self.hand_out(&new, waiting);
        Some(())
    }

    fn push(&mut self, verts: [u32; 3]) -> usize {
        let [a, b, c] = verts.map(|v| self.at(v));
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let number = self.sides.len();
        self.sides.push(Some(Side { verts, normal, outside: Vec::new() }));
        for i in 0..3 {
            self.edges.insert((verts[i], verts[(i + 1) % 3]), number);
        }
        number
    }

    /// How far a point is in front of a side.
    fn height(&self, side: &Side, point: u32) -> f64 {
        (self.at(point) - self.at(side.verts[0])).dot(side.normal)
    }

    /// Lets points wait at one of the sides that they are in front of. The others are inside.
    fn hand_out(&mut self, sides: &[usize], points: Vec<u32>) {
        for point in points {
            let sees = |&i: &usize| self.sides[i].as_ref().is_some_and(|s| self.height(s, point) > self.flat);
            if let Some(i) = sides.iter().copied().find(sees)
                && let Some(side) = &mut self.sides[i]
            {
                side.outside.push(point);
            }
        }
    }

    /// The point that stands out most, and the side where it waits.
    fn farthest(&self) -> Option<(usize, u32)> {
        let waiting = self.sides.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?)));
        let best = waiting.filter_map(|(i, side)| {
            let from = self.at(side.verts[0]);
            let (height, v) = self.best(side.outside.iter().copied(), |p| (p - from).dot(side.normal))?;
            Some((height, i, v))
        });
        best.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i, v)| (i, v))
    }

    /// Replaces every side that a point sees by new ones that lead to it.
    fn add(&mut self, seen: usize, point: u32) {
        let mut open = vec![seen];
        let mut waiting = Vec::new();
        let mut border = Vec::new();
        while let Some(i) = open.pop() {
            let Some(side) = self.sides[i].take() else { continue };
            for k in 0..3 {
                let (a, b) = (side.verts[k], side.verts[(k + 1) % 3]);
                self.edges.remove(&(a, b));
                let Some(&next) = self.edges.get(&(b, a)) else { continue };
                // Sides that the point lies on are cut again, or thin ones would be left.
                match &self.sides[next] {
                    Some(other) if self.height(other, point) > -self.flat => open.push(next),
                    _ => border.push((a, b)),
                }
            }
            waiting.extend(side.outside);
        }
        let new: Vec<usize> = border.into_iter().map(|(a, b)| self.push([a, b, point])).collect();
        waiting.retain(|&w| w != point);
        self.hand_out(&new, waiting);
    }
}
