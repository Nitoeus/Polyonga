//! Fewer triangles with the same shape, by merging the edges that matter least.

use crate::mesh::{Face, Mesh};
use crate::quadric::Quadric;
use crate::sharp::edge_key;
use crate::topology::unique_edges;
use crate::triangulate::triangulate;
use glam::DVec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Borders of holes and colors count this much more than the surface.
const BORDER: f64 = 30.0;

/// Reduces a mesh to about `ratio` of its triangles. Stops earlier when the shape would
/// break. A ratio of one changes nothing.
pub fn decimate(mesh: &Mesh, ratio: f32, keep_colors: bool) -> Mesh {
    if share(mesh, ratio) >= mesh.triangle_count() {
        return mesh.clone();
    }
    let slots: Vec<u32> = mesh.faces.iter().map(|f| u32::from(f.slot)).collect();
    let mut work = Work::new(mesh, &slots, keep_colors, |_| false);
    work.run(share(mesh, ratio));
    let mut out = work.finish(mesh);
    out.mesh.faces.iter_mut().zip(out.kinds).for_each(|(f, slot)| f.slot = slot as u16);
    out.mesh
}

/// A mesh with fewer triangles, and what each of them belongs to.
pub struct Reduced {
    pub mesh: Mesh,
    pub kinds: Vec<u32>,
    /// The vertex that every old one is a part of now, or [`u32::MAX`].
    pub into: Vec<u32>,
}

/// Reduces a mesh in several steps, from the largest ratio to the smallest. Faces of
/// different `kinds` keep the border between them, and so do edges that `is_cut` names.
/// The slots of the faces are lost.
pub fn reduce(mesh: &Mesh, kinds: &[u32], is_cut: impl Fn((u32, u32)) -> bool, ratios: &[f32]) -> Vec<Reduced> {
    let mut work = Work::new(mesh, kinds, true, is_cut);
    let step = |&ratio: &f32| {
        work.run(share(mesh, ratio));
        work.finish(mesh)
    };
    ratios.iter().map(step).collect()
}

fn share(mesh: &Mesh, ratio: f32) -> usize {
    (mesh.triangle_count() as f64 * f64::from(ratio.clamp(0.0, 1.0))).round() as usize
}

struct Work {
    positions: Vec<DVec3>,
    quadrics: Vec<Quadric>,
    /// Counts the changes of a vertex, so that old entries of the queue are recognized.
    versions: Vec<u32>,
    /// Vertex that a removed one was merged into.
    into: Vec<u32>,
    around: Vec<Vec<u32>>,
    triangles: Vec<Option<[u32; 3]>>,
    kinds: Vec<u32>,
    count: usize,
    queue: BinaryHeap<Reverse<Step>>,
}

/// Merging of two vertices. Costs are never negative, so their bits sort like the numbers.
type Step = (u64, u32, u32, u32, u32);

impl Work {
    fn new(mesh: &Mesh, kinds: &[u32], keeps_kinds: bool, is_cut: impl Fn((u32, u32)) -> bool) -> Self {
        let positions: Vec<DVec3> = mesh.positions.iter().map(|p| p.as_dvec3()).collect();
        let mut work = Self {
            quadrics: vec![Quadric::EMPTY; positions.len()],
            versions: vec![0; positions.len()],
            into: (0..positions.len() as u32).collect(),
            around: vec![Vec::new(); positions.len()],
            triangles: Vec::new(),
            kinds: Vec::new(),
            count: 0,
            queue: BinaryHeap::new(),
            positions,
        };
        for (face, &kind) in mesh.faces.iter().zip(kinds) {
            for triangle in triangulate(mesh, &face.verts) {
                let number = work.triangles.len() as u32;
                triangle.iter().for_each(|&v| work.around[v as usize].push(number));
                let area = work.area(triangle);
                let plane = Quadric::plane(area.normalize_or_zero(), work.at(triangle[0]), area.length());
                triangle.iter().for_each(|&v| work.quadrics[v as usize].add(&plane));
                work.triangles.push(Some(triangle));
                work.kinds.push(kind);
            }
        }
        work.count = work.triangles.len();
        let edges = work.edges();
        for &(a, b) in &edges {
            let sides = work.sides(a, b);
            let kind = |i: usize| work.kinds[sides[i] as usize];
            let is_border = sides.len() != 2 || (keeps_kinds && kind(0) != kind(1));
            if is_border || mesh.sharp.contains(&(a, b)) || is_cut((a, b)) {
                work.hold(a, b, &sides);
            }
        }
        for (a, b) in edges {
            work.offer(a, b);
        }
        work
    }

    fn edges(&self) -> Vec<(u32, u32)> {
        let sides = |t: &[u32; 3]| [edge_key(t[0], t[1]), edge_key(t[1], t[2]), edge_key(t[2], t[0])];
        let mut edges: Vec<_> = self.triangles.iter().flatten().flat_map(sides).collect();
        edges.sort_unstable();
        edges.dedup();
        edges
    }

    fn at(&self, v: u32) -> DVec3 {
        self.positions[v as usize]
    }

    fn area(&self, [a, b, c]: [u32; 3]) -> DVec3 {
        (self.at(b) - self.at(a)).cross(self.at(c) - self.at(a))
    }

    /// Triangles at both ends of an edge.
    fn sides(&self, a: u32, b: u32) -> Vec<u32> {
        let other = &self.around[b as usize];
        self.around[a as usize].iter().copied().filter(|t| other.contains(t)).collect()
    }

    /// Keeps a border in place with walls that stand on it.
    fn hold(&mut self, a: u32, b: u32, sides: &[u32]) {
        let along = self.at(b) - self.at(a);
        for &side in sides {
            let Some(triangle) = self.triangles[side as usize] else { continue };
            let wall = along.cross(self.area(triangle)).normalize_or_zero();
            let plane = Quadric::plane(wall, self.at(a), along.length_squared() * BORDER);
            self.quadrics[a as usize].add(&plane);
            self.quadrics[b as usize].add(&plane);
        }
    }

    fn sum(&self, a: u32, b: u32) -> Quadric {
        let mut sum = self.quadrics[a as usize];
        sum.add(&self.quadrics[b as usize]);
        sum
    }

    /// Where the merged vertex belongs.
    fn place(&self, a: u32, b: u32) -> DVec3 {
        let (sum, p, q) = (self.sum(a, b), self.at(a), self.at(b));
        let middle = (p + q) * 0.5;
        if let Some(best) = sum.best().filter(|best| best.distance(middle) < p.distance(q) * 2.0) {
            return best;
        }
        let better = |x: DVec3, y: DVec3| if sum.error(y) < sum.error(x) { y } else { x };
        better(better(middle, p), q)
    }

    fn offer(&mut self, a: u32, b: u32) {
        let length = self.at(a).distance_squared(self.at(b));
        // On flat parts every merge is free, so short edges go first.
        let cost = self.sum(a, b).error(self.place(a, b)) + length * length * 1e-10;
        let versions = (self.versions[a as usize], self.versions[b as usize]);
        self.queue.push(Reverse((cost.to_bits(), a, b, versions.0, versions.1)));
    }

    fn run(&mut self, target: usize) {
        while self.count > target {
            let Some(Reverse((_, a, b, at_a, at_b))) = self.queue.pop() else { return };
            let is_current = self.versions[a as usize] == at_a && self.versions[b as usize] == at_b;
            if is_current && self.into[a as usize] == a && self.into[b as usize] == b {
                let place = self.place(a, b);
                if self.can_merge(a, b, place) {
                    self.merge(a, b, place);
                }
            }
        }
    }

    fn neighbors(&self, v: u32) -> Vec<u32> {
        let corners = self.around[v as usize].iter().filter_map(|&t| self.triangles[t as usize]).flatten();
        let mut out: Vec<u32> = corners.filter(|&w| w != v).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn is_open(&self, v: u32) -> bool {
        self.neighbors(v).iter().any(|&w| self.sides(v, w).len() == 1)
    }

    fn can_merge(&self, a: u32, b: u32, place: DVec3) -> bool {
        let sides = self.sides(a, b);
        let (near_a, near_b) = (self.neighbors(a), self.neighbors(b));
        let shared = near_a.iter().filter(|v| near_b.contains(v)).count();
        // Anything else would pinch the surface or fold it onto itself.
        let is_sheet = matches!(sides.len(), 1 | 2) && shared == sides.len();
        if !is_sheet || near_a.len() + near_b.len() - shared - 2 < 3 {
            return false;
        }
        if sides.len() == 2 && self.is_open(a) && self.is_open(b) {
            return false;
        }
        let others = self.around[a as usize].iter().chain(&self.around[b as usize]).filter(|t| !sides.contains(t));
        others.filter_map(|&t| self.triangles[t as usize]).all(|triangle| {
            let [x, y, z] = triangle.map(|v| if v == a || v == b { place } else { self.at(v) });
            let (before, after) = (self.area(triangle), (y - x).cross(z - x));
            let longest = (y - x).length_squared().max((z - y).length_squared()).max((x - z).length_squared());
            after.length() > longest * 1e-3 && after.dot(before) > 0.2 * after.length() * before.length()
        })
    }

    fn merge(&mut self, a: u32, b: u32, place: DVec3) {
        for side in self.sides(a, b) {
            if let Some(triangle) = self.triangles[side as usize].take() {
                triangle.iter().for_each(|&v| self.around[v as usize].retain(|&t| t != side));
                self.count -= 1;
            }
        }
        for t in std::mem::take(&mut self.around[b as usize]) {
            if let Some(triangle) = &mut self.triangles[t as usize] {
                triangle.iter_mut().filter(|v| **v == b).for_each(|v| *v = a);
            }
            self.around[a as usize].push(t);
        }
        self.quadrics[a as usize] = self.sum(a, b);
        self.positions[a as usize] = place;
        self.into[b as usize] = a;
        self.versions[a as usize] += 1;
        for v in self.neighbors(a) {
            self.offer(a, v);
        }
    }

    /// The vertex that is left of every one.
    fn last(&self) -> Vec<u32> {
        let mut into = self.into.clone();
        for v in 0..into.len() {
            let mut end = v;
            while into[end] as usize != end {
                // Shorter ways for the next ones.
                into[end] = into[into[end] as usize];
                end = into[end] as usize;
            }
            into[v] = end as u32;
        }
        into
    }

    fn finish(&self, source: &Mesh) -> Reduced {
        let last = self.last();
        let mut out = Mesh { positions: self.positions.iter().map(|p| p.as_vec3()).collect(), ..Mesh::default() };
        out.faces.extend(self.triangles.iter().flatten().map(|t| Face::new(*t, 0)));
        let left = self.triangles.iter().zip(&self.kinds);
        let kinds = left.filter_map(|(t, &kind)| t.map(|_| kind)).collect();
        if !source.sharp.is_empty() {
            let known = unique_edges(&out);
            let kept = source.sharp.iter().map(|&(a, b)| edge_key(last[a as usize], last[b as usize]));
            out.sharp = kept.filter(|e| known.binary_search(e).is_ok()).collect();
        }
        out.drop_unused();
        let mut places = vec![u32::MAX; last.len()];
        for (old, new) in self.triangles.iter().flatten().zip(&out.faces) {
            old.iter().zip(&new.verts).for_each(|(&old, &new)| places[old as usize] = new);
        }
        Reduced { mesh: out, kinds, into: last.iter().map(|&v| places[v as usize]).collect() }
    }
}
