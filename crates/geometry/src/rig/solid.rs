//! Fills a mesh with small cubes, to find ways through its inside.

use crate::Bounds;
use glam::Vec3;

/// Steps to the 26 cells around one, with ten times their length.
const STEPS: [(i32, u32); 4] = [(0, 0), (1, 10), (2, 14), (3, 17)];

pub struct Solid {
    /// Lowest corner of the first cell.
    origin: Vec3,
    pub cell: f32,
    pub size: [usize; 3],
    filled: Vec<bool>,
}

impl Solid {
    /// `resolution` is the number of cells along the longest side.
    pub fn new(positions: &[Vec3], triangles: &[[u32; 3]], resolution: usize) -> Self {
        let corners = |t: &[u32; 3]| t.map(|v| positions[v as usize]);
        let bounds = Bounds::from_points(triangles.iter().flat_map(corners));
        let cell = (bounds.size().max_element() / resolution as f32).max(1e-6);
        // Odd, so that one row of cells lies exactly in the middle.
        let size = bounds.size().to_array().map(|s| (s / cell / 2.0).ceil() as usize * 2 + 3);
        let origin = bounds.center() - Vec3::from_array(size.map(|s| s as f32)) * cell * 0.5;
        let mut out = Self { origin, cell, size, filled: vec![false; size.iter().product()] };
        if !bounds.is_empty() {
            out.fill_inside(triangles.iter().map(corners));
            out.fill_surface(triangles.iter().map(corners));
        }
        out
    }

    fn index(&self, [i, j, k]: [usize; 3]) -> usize {
        (k * self.size[1] + j) * self.size[0] + i
    }

    fn place(&self, index: usize) -> [usize; 3] {
        let [x, y, _] = self.size;
        [index % x, index / x % y, index / (x * y)]
    }

    pub fn center(&self, at: [usize; 3]) -> Vec3 {
        self.origin + (Vec3::from_array(at.map(|v| v as f32)) + 0.5) * self.cell
    }

    /// The cell around a point, if there is one.
    pub fn cell_at(&self, point: Vec3) -> Option<[usize; 3]> {
        let at = ((point - self.origin) / self.cell).floor();
        let size = Vec3::from_array(self.size.map(|s| s as f32));
        (at.cmpge(Vec3::ZERO).all() && at.cmplt(size).all()).then(|| at.to_array().map(|v| v as usize))
    }

    pub fn is_filled(&self, at: [usize; 3]) -> bool {
        self.filled[self.index(at)]
    }

    pub fn contains(&self, point: Vec3) -> bool {
        self.cell_at(point).is_some_and(|at| self.is_filled(at))
    }

    /// Middles of all filled cells.
    pub fn cells(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.filled.iter().enumerate().filter(|(_, is)| **is).map(|(i, _)| self.center(self.place(i)))
    }

    /// Follows lines along z and counts how often they enter and leave.
    fn fill_inside(&mut self, triangles: impl Iterator<Item = [Vec3; 3]>) {
        // A little beside the middle, because many models have edges exactly there.
        let (shift_x, shift_y) = (0.4871, 0.5093);
        let mut crossings: Vec<(usize, f32, i32)> = Vec::new();
        for [a, b, c] in triangles {
            let area = (b - a).truncate().perp_dot((c - a).truncate());
            if area.abs() < 1e-12 {
                continue;
            }
            let (min, max) = ((a.min(b).min(c) - self.origin) / self.cell, (a.max(b).max(c) - self.origin) / self.cell);
            for j in min.y.max(0.0) as usize..=(max.y as usize).min(self.size[1] - 1) {
                for i in min.x.max(0.0) as usize..=(max.x as usize).min(self.size[0] - 1) {
                    let p = self.origin.truncate() + glam::vec2(i as f32 + shift_x, j as f32 + shift_y) * self.cell;
                    let v = (p - a.truncate()).perp_dot((c - a).truncate()) / area;
                    let w = (b - a).truncate().perp_dot(p - a.truncate()) / area;
                    if v >= 0.0 && w >= 0.0 && v + w < 1.0 {
                        let z = a.z + (b.z - a.z) * v + (c.z - a.z) * w;
                        crossings.push((j * self.size[0] + i, z, if area < 0.0 { 1 } else { -1 }));
                    }
                }
            }
        }
        crossings.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let layer = self.size[0] * self.size[1];
        let mut depth = 0;
        for pair in crossings.windows(2) {
            let ((column, from, way), (next, to, _)) = (pair[0], pair[1]);
            depth += way;
            if column != next {
                depth = 0;
                continue;
            }
            if depth != 0 {
                let cells = |z: f32| ((z - self.origin.z) / self.cell - 0.5).ceil().max(0.0) as usize;
                for k in cells(from)..cells(to).min(self.size[2]) {
                    self.filled[k * layer + column] = true;
                }
            }
        }
    }

    fn fill_surface(&mut self, triangles: impl Iterator<Item = [Vec3; 3]>) {
        for [a, b, c] in triangles {
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            let n = (longest / (self.cell * 0.7)).ceil().max(1.0) as usize;
            for i in 0..=n {
                for j in 0..=n - i {
                    let (v, w) = (i as f32 / n as f32, j as f32 / n as f32);
                    if let Some(at) = self.cell_at(a + (b - a) * v + (c - a) * w) {
                        let index = self.index(at);
                        self.filled[index] = true;
                    }
                }
            }
        }
    }

    /// Length of the shortest way through filled cells to any of some points. Infinite
    /// where there is no way.
    pub fn ways(&self, from: impl Iterator<Item = Vec3>) -> Vec<f32> {
        const RING: usize = 18;
        let mut found = vec![u32::MAX; self.filled.len()];
        // Every step costs less than the ring is long, so its lists never mix.
        let mut open: [Vec<usize>; RING] = Default::default();
        for at in from.filter_map(|p| self.cell_at(p)).filter(|&at| self.is_filled(at)) {
            let index = self.index(at);
            found[index] = 0;
            open[0].push(index);
        }
        let (mut cost, mut empty) = (0u32, 0);
        while empty < RING {
            let list = std::mem::take(&mut open[cost as usize % RING]);
            empty = if list.is_empty() { empty + 1 } else { 0 };
            for index in list {
                if found[index] == cost {
                    self.around(index, |next, length| {
                        if self.filled[next] && cost + length < found[next] {
                            found[next] = cost + length;
                            open[(cost + length) as usize % RING].push(next);
                        }
                    });
                }
            }
            cost += 1;
        }
        let length = |c: u32| if c == u32::MAX { f32::INFINITY } else { c as f32 * 0.1 * self.cell };
        found.into_iter().map(length).collect()
    }

    fn around(&self, index: usize, mut visit: impl FnMut(usize, u32)) {
        let at = self.place(index).map(|v| v as i32);
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1i32 {
                    let step = [x, y, z];
                    let next: [i32; 3] = std::array::from_fn(|a| at[a] + step[a]);
                    let is_inside = (0..3).all(|a| next[a] >= 0 && next[a] < self.size[a] as i32);
                    let length = STEPS[step.iter().filter(|s| **s != 0).count()].1;
                    if is_inside && length > 0 {
                        visit(self.index(next.map(|v| v as usize)), length);
                    }
                }
            }
        }
    }

    /// Value of a cell from [`Self::ways`] at a point of the surface.
    pub fn value(&self, values: &[f32], point: Vec3) -> f32 {
        self.cell_at(point).map_or(f32::INFINITY, |at| values[self.index(at)])
    }
}
