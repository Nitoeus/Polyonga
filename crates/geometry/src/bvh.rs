//! Search tree over the triangles of a mesh, to find what a ray hits.

use crate::field::closest;
use crate::mesh::{Bounds, Mesh};
use crate::parallel;
use crate::triangulate::each_triangle;
use glam::Vec3;

const LEAF: usize = 4;

/// Faces and triangles that are worth another thread.
const SHARE: usize = 8192;

struct Triangle {
    corners: [Vec3; 3],
    verts: [u32; 3],
    face: u32,
}

struct Node {
    bounds: Bounds,
    /// First triangle of a leaf, or the second child; the first child follows its parent.
    start: u32,
    /// Number of triangles, zero for inner nodes.
    count: u32,
}

/// The closest place of the surface to a point.
pub struct Near {
    /// Place of the triangle in the tree, a good guess for the next search nearby.
    pub slot: usize,
    pub face: usize,
    pub point: Vec3,
}

#[derive(Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
}

impl std::fmt::Debug for Bvh {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Bvh({} triangles)", self.triangles.len())
    }
}

impl Bvh {
    pub fn new(mesh: &Mesh) -> Self {
        let parts: Vec<_> = parallel::ranges(mesh.faces.len(), SHARE).collect();
        let parts = parallel::each(&parts, |faces| {
            let mut triangles = Vec::with_capacity(faces.len() * 2);
            for face in faces.clone() {
                each_triangle(mesh, &mesh.faces[face].verts, |verts| {
                    let corners = verts.map(|v| mesh.positions[v as usize]);
                    triangles.push(Triangle { corners, verts, face: face as u32 });
                });
            }
            triangles
        });
        let mut triangles: Vec<Triangle> = parts.into_iter().flatten().collect();
        let mut nodes = Vec::new();
        if !triangles.is_empty() {
            split(&mut nodes, &mut triangles, 0, parallel::threads());
        }
        Self { nodes, triangles }
    }

    /// Follows vertices that moved. Much faster than a new tree, which would only be better
    /// after big changes.
    pub fn refit(&mut self, mesh: &Mesh) {
        for triangle in &mut self.triangles {
            triangle.corners = triangle.verts.map(|v| mesh.positions[v as usize]);
        }
        // Children come after their parents.
        for i in (0..self.nodes.len()).rev() {
            let node = &self.nodes[i];
            let first = node.start as usize;
            self.nodes[i].bounds = if node.count == 0 {
                self.nodes[i + 1].bounds.union(self.nodes[first].bounds)
            } else {
                Bounds::from_points(self.triangles[first..first + node.count as usize].iter().flat_map(|t| t.corners))
            };
        }
    }

    /// Points of a triangle that a search found, and where they are.
    pub fn triangle(&self, slot: usize) -> ([u32; 3], [Vec3; 3]) {
        (self.triangles[slot].verts, self.triangles[slot].corners)
    }

    /// Longest side of the box around everything.
    pub fn size(&self) -> f32 {
        self.nodes.first().map_or(0.0, |n| n.bounds.size().max_element())
    }

    /// Closest triangle to a point. `extra` is added to the squared distance of a face and
    /// must not be negative.
    pub fn nearest(&self, point: Vec3, guess: Option<usize>, extra: impl Fn(usize) -> f32) -> Option<Near> {
        let mut best = (f32::INFINITY, Near { slot: 0, face: 0, point });
        let test = |slot: usize, best: &mut (f32, Near)| {
            let Triangle { corners, face, .. } = &self.triangles[slot];
            let on = closest(point, *corners);
            let cost = on.distance_squared(point) + extra(*face as usize);
            if cost < best.0 {
                *best = (cost, Near { slot, face: *face as usize, point: on });
            }
        };
        if let Some(slot) = guess.filter(|&s| s < self.triangles.len()) {
            test(slot, &mut best);
        }
        let away = |i: usize| {
            let Bounds { min, max } = self.nodes[i].bounds;
            point.clamp(min, max).distance_squared(point)
        };
        let mut open = Vec::with_capacity(64);
        open.extend(self.nodes.first().map(|_| (away(0), 0)));
        while let Some((distance, i)) = open.pop() {
            if distance >= best.0 {
                continue;
            }
            let Node { start, count, .. } = self.nodes[i];
            let first = start as usize;
            if count > 0 {
                (first..first + count as usize).for_each(|slot| test(slot, &mut best));
                continue;
            }
            // The closer child comes next.
            let (a, b) = ((away(first), first), (away(i + 1), i + 1));
            open.extend(if a.0 > b.0 { [a, b] } else { [b, a] });
        }
        (best.0 < f32::INFINITY).then_some(best.1)
    }

    /// Calls `found` for the corners of every triangle that may touch a box.
    pub fn inside(&self, area: Bounds, mut found: impl FnMut([u32; 3])) {
        let touches = |b: Bounds| b.min.cmple(area.max).all() && b.max.cmpge(area.min).all();
        let mut open = Vec::with_capacity(64);
        open.extend(self.nodes.first().map(|_| 0));
        while let Some(i) = open.pop() {
            let node = &self.nodes[i];
            if !touches(node.bounds) {
                continue;
            }
            let first = node.start as usize;
            if node.count == 0 {
                open.extend([first, i + 1]);
            } else {
                self.triangles[first..first + node.count as usize].iter().for_each(|t| found(t.verts));
            }
        }
    }

    /// Closest face on a ray and its distance in lengths of `dir`.
    pub fn hit(&self, origin: Vec3, dir: Vec3) -> Option<(f32, usize)> {
        self.hit_if(origin, dir, |_| true)
    }

    /// Like [Self::hit], but looks through faces that are not wanted.
    pub fn hit_if(&self, origin: Vec3, dir: Vec3, wanted: impl Fn(usize) -> bool) -> Option<(f32, usize)> {
        self.hit_within(origin, dir, f32::INFINITY, wanted)
    }

    /// Like [Self::hit_if], but only up to a distance.
    pub fn hit_within(
        &self,
        origin: Vec3,
        dir: Vec3,
        distance: f32,
        wanted: impl Fn(usize) -> bool,
    ) -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        let mut open = Vec::with_capacity(64);
        open.extend(self.nodes.first().map(|_| 0));
        while let Some(i) = open.pop() {
            let node = &self.nodes[i];
            let limit = best.map_or(distance, |b| b.0);
            if entry(origin, dir, node.bounds).is_none_or(|near| near > limit) {
                continue;
            }
            if node.count == 0 {
                open.extend([node.start as usize, i + 1]);
                continue;
            }
            let first = node.start as usize;
            for triangle in &self.triangles[first..first + node.count as usize] {
                let hit = hit_triangle(origin, dir, triangle.corners);
                if let Some(t) =
                    hit.filter(|&t| t < limit.min(best.map_or(limit, |b| b.0)) && wanted(triangle.face as usize))
                {
                    best = Some((t, triangle.face as usize));
                }
            }
        }
        best
    }
}

/// Adds the nodes for some triangles, which start at `first` in the whole list, and sorts
/// them on the way. The tree does not depend on the number of threads.
fn split(nodes: &mut Vec<Node>, triangles: &mut [Triangle], first: usize, threads: usize) {
    let center = |t: &Triangle| t.corners[0] + t.corners[1] + t.corners[2];
    let bounds = Bounds::from_points(triangles.iter().flat_map(|t| t.corners));
    let node = nodes.len();
    nodes.push(Node { bounds, start: first as u32, count: triangles.len() as u32 });
    if triangles.len() <= LEAF {
        return;
    }
    let size = Bounds::from_points(triangles.iter().map(center)).size();
    let axis = size.max_position();
    let half = triangles.len() / 2;
    triangles.select_nth_unstable_by(half, |a, b| center(a)[axis].total_cmp(&center(b)[axis]));
    let is_shared = threads > 1 && triangles.len() > SHARE;
    let (left, right) = triangles.split_at_mut(half);
    if is_shared {
        let mut others = Vec::new();
        std::thread::scope(|scope| {
            scope.spawn(|| split(&mut others, right, first + half, threads / 2));
            split(nodes, left, first, threads.div_ceil(2));
        });
        // Only inner nodes point to other nodes.
        let offset = nodes.len() as u32;
        others.iter_mut().filter(|n| n.count == 0).for_each(|n| n.start += offset);
        (nodes[node].start, nodes[node].count) = (offset, 0);
        nodes.append(&mut others);
        return;
    }
    split(nodes, left, first, 1);
    (nodes[node].start, nodes[node].count) = (nodes.len() as u32, 0);
    split(nodes, right, first + half, 1);
}

/// Where a ray enters a box, in lengths of `dir`; negative for one that starts inside.
pub fn entry(origin: Vec3, dir: Vec3, bounds: Bounds) -> Option<f32> {
    let inverse = dir.recip();
    let (a, b) = ((bounds.min - origin) * inverse, (bounds.max - origin) * inverse);
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    // Flat boxes and rays along an axis produce NaN, which must not reject the box.
    let is_missed = near > far + 1e-4 * far.abs().max(1.0) || far < 0.0;
    (!is_missed).then_some(near)
}

fn hit_triangle(origin: Vec3, dir: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let p = dir.cross(ac);
    let det = ab.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = origin - a;
    let u = s.dot(p) / det;
    let q = s.cross(ab);
    let v = dir.dot(q) / det;
    let t = ac.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}
