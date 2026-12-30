//! Distances to a closed mesh on a regular grid, negative inside.

use crate::mesh::{Bounds, Mesh};
use crate::triangulate::triangulate;
use glam::{DVec2, IVec3, Vec3};
use std::collections::VecDeque;

/// More samples than this would take too much time and memory.
const MAX_SAMPLES: usize = 6_000_000;
const NOTHING: u32 = u32::MAX;

#[derive(Clone, Copy)]
pub struct Grid {
    pub origin: Vec3,
    pub cell: f32,
    pub size: IVec3,
}

impl Grid {
    /// Covers the bounds with some space around. The middle of the bounds is the middle of
    /// the grid, so that symmetric shapes stay symmetric.
    pub fn around(bounds: Bounds, cell: f32) -> Result<Self, String> {
        if !(cell.is_finite() && cell > 0.0) {
            return Err("the detail has to be larger than zero".into());
        }
        let half = (bounds.size() / cell * 0.5).ceil() + 2.0;
        let samples = (half * 2.0 + 1.0).as_dvec3().element_product();
        if samples > MAX_SAMPLES as f64 {
            return Err("the detail is too fine for an object of this size".into());
        }
        Ok(Self { origin: bounds.center() - half * cell, cell, size: (half * 2.0 + 1.0).as_ivec3() })
    }

    pub fn len(&self) -> usize {
        self.size.element_product() as usize
    }

    pub fn index(&self, at: IVec3) -> usize {
        ((at.z * self.size.y + at.y) * self.size.x + at.x) as usize
    }

    pub fn point(&self, at: IVec3) -> Vec3 {
        self.origin + at.as_vec3() * self.cell
    }

    pub fn has(&self, at: IVec3) -> bool {
        at.min_element() >= 0 && at.cmplt(self.size).all()
    }

    /// Every sample inside a box.
    pub fn inside(&self, low: IVec3, high: IVec3) -> impl Iterator<Item = IVec3> + use<> {
        let (low, high) = (low.max(IVec3::ZERO), high.min(self.size - 1));
        let row = move |y, z| (low.x..=high.x).map(move |x| IVec3::new(x, y, z));
        (low.z..=high.z).flat_map(move |z| (low.y..=high.y).flat_map(move |y| row(y, z)))
    }
}

pub struct Field {
    pub distances: Vec<f32>,
    /// Closest triangle of each sample near the surface.
    nearest: Vec<u32>,
    slots: Vec<u16>,
}

impl Field {
    /// Distances are exact up to `reach`; farther samples only know their side.
    pub fn new(mesh: &Mesh, grid: &Grid, reach: f32) -> Self {
        let mut triangles = Vec::new();
        let mut slots = Vec::new();
        for face in &mesh.faces {
            for triangle in triangulate(mesh, &face.verts) {
                triangles.push(triangle.map(|v| mesh.positions[v as usize]));
                slots.push(face.slot);
            }
        }
        let mut out = Self { distances: vec![reach; grid.len()], nearest: vec![NOTHING; grid.len()], slots };
        out.measure(grid, &triangles, reach);
        out.find_sides(grid, &triangles);
        out
    }

    /// Color slot of the surface next to a sample.
    pub fn slot(&self, sample: usize) -> Option<u16> {
        self.slots.get(self.nearest[sample] as usize).copied()
    }

    fn measure(&mut self, grid: &Grid, triangles: &[[Vec3; 3]], reach: f32) {
        let mut queue = VecDeque::new();
        let try_at = |out: &mut Self, queue: &mut VecDeque<IVec3>, at: IVec3, triangle: u32| {
            let (index, point) = (grid.index(at), grid.point(at));
            let distance = closest(point, triangles[triangle as usize]).distance(point);
            if distance < out.distances[index] {
                out.distances[index] = distance;
                out.nearest[index] = triangle;
                queue.push_back(at);
            }
        };
        let cell = |p: Vec3| (p - grid.origin) / grid.cell;
        for (i, triangle) in triangles.iter().enumerate() {
            let bounds = Bounds::from_points(*triangle);
            let normal = (triangle[1] - triangle[0]).cross(triangle[2] - triangle[0]).normalize_or_zero();
            let (low, high) = (cell(bounds.min).floor().as_ivec3(), cell(bounds.max).ceil().as_ivec3());
            for at in grid.inside(low, high) {
                if (grid.point(at) - triangle[0]).dot(normal).abs() < grid.cell * 1.8 {
                    try_at(self, &mut queue, at, i as u32);
                }
            }
        }
        // Samples farther away ask the same triangles as their neighbors.
        while let Some(at) = queue.pop_front() {
            let triangle = self.nearest[grid.index(at)];
            for step in [IVec3::X, IVec3::Y, IVec3::Z] {
                for next in [at - step, at + step] {
                    if grid.has(next) && self.nearest[grid.index(next)] != triangle {
                        try_at(self, &mut queue, next, triangle);
                    }
                }
            }
        }
        let on_surface = grid.cell * 1e-4;
        self.distances.iter_mut().for_each(|d| *d = d.clamp(on_surface, reach));
    }

    /// Rows along x are inside wherever they have entered the mesh more often than left it.
    fn find_sides(&mut self, grid: &Grid, triangles: &[[Vec3; 3]]) {
        let rows = (grid.size.y * grid.size.z) as usize;
        let mut crossings: Vec<Vec<(f32, i32)>> = vec![Vec::new(); rows];
        for &triangle in triangles {
            let flat = triangle.map(|p| DVec2::new(p.y.into(), p.z.into()));
            let area = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
            if area == 0.0 {
                continue;
            }
            let bounds = Bounds::from_points(triangle);
            let low = ((bounds.min - grid.origin) / grid.cell).floor().as_ivec3().with_x(0);
            let high = ((bounds.max - grid.origin) / grid.cell).ceil().as_ivec3().with_x(0);
            for at in grid.inside(low, high) {
                let point = grid.point(at);
                let p = DVec2::new(point.y.into(), point.z.into());
                let [a, b, c] = [0, 1, 2].map(|i| is_left(flat[i], flat[(i + 1) % 3], p));
                if a == b && b == c && a == (area > 0.0) {
                    let part = |i: usize| (flat[(i + 1) % 3] - p).perp_dot(flat[(i + 2) % 3] - p) / area;
                    let x: f64 = (0..3).map(|i| part(i) * f64::from(triangle[i].x)).sum();
                    crossings[(at.z * grid.size.y + at.y) as usize].push((x as f32, if area > 0.0 { 1 } else { -1 }));
                }
            }
        }
        let width = grid.size.x as usize;
        for (row, crossings) in crossings.iter_mut().enumerate() {
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut inside, mut next) = (0, 0);
            for x in 0..width {
                let at = grid.origin.x + x as f32 * grid.cell;
                while next < crossings.len() && crossings[next].0 < at {
                    inside -= crossings[next].1;
                    next += 1;
                }
                let distance = &mut self.distances[row * width + x];
                // Samples right on the surface always count as outside.
                if inside > 0 && *distance > grid.cell * 1.01e-4 {
                    *distance = -*distance;
                }
            }
        }
    }
}

/// Two triangles that share an edge get opposite answers, also for a point right on it.
fn is_left(a: DVec2, b: DVec2, p: DVec2) -> bool {
    let is_ordered = (a.x, a.y) < (b.x, b.y);
    let (from, to) = if is_ordered { (a, b) } else { (b, a) };
    ((to - from).perp_dot(p - from) >= 0.0) == is_ordered
}

/// Point of a triangle that is closest to `p`.
pub fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let (d3, d4) = (ab.dot(p - b), ac.dot(p - b));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let (d5, d6) = (ab.dot(p - c), ac.dot(p - c));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let sum = va + vb + vc;
    if sum <= 0.0 { a } else { a + ab * (vb / sum) + ac * (vc / sum) }
}
