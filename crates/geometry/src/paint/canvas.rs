//! Finds the place on a mesh that every pixel of its picture belongs to.

use crate::bvh::Bvh;
use crate::mesh::{Bounds, Mesh};
use crate::triangulate::triangulate;
use crate::unwrap::Uvs;
use glam::{Vec2, Vec3};

/// Pixels around each piece that get its colors too, so that no gap shows at its border.
const MARGIN: usize = 8;
/// Pixels along each side of the squares that are skipped together.
const TILE: usize = 16;
const NOBODY: u32 = u32::MAX;

pub struct Triangle {
    corners: [Vec3; 3],
    /// Corners on the picture, in pixels.
    flat: [Vec2; 3],
    /// Turn a way on the picture into parts of the two edges at the first corner.
    along: [Vec2; 2],
    pub normal: Vec3,
    pub piece: u32,
    pub face: u32,
}

impl Triangle {
    fn new(corners: [Vec3; 3], flat: [Vec2; 3], piece: u32, face: u32) -> Self {
        let (u, v) = (flat[1] - flat[0], flat[2] - flat[0]);
        let area = u.perp_dot(v);
        let scale = if area.abs() > 1e-9 { 1.0 / area } else { 0.0 };
        let along = [Vec2::new(v.y, -v.x) * scale, Vec2::new(-u.y, u.x) * scale];
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
        Self { corners, flat, along, normal, piece, face }
    }

    fn parts(&self, pixel: Vec2) -> [f32; 2] {
        self.along.map(|a| a.dot(pixel - self.flat[0]))
    }

    fn covers(&self, pixel: Vec2) -> bool {
        let [a, b] = self.parts(pixel);
        a >= -1e-4 && b >= -1e-4 && a + b <= 1.0002 && self.along[0] != Vec2::ZERO
    }

    /// Parts of the two edges for a pixel, or for the closest one that the triangle covers.
    pub fn inside(&self, pixel: Vec2) -> [f32; 2] {
        let [a, b] = self.parts(pixel);
        if a < 0.0 || b < 0.0 || a + b > 1.0 { self.parts(self.nearest(pixel)) } else { [a, b] }
    }

    /// Twice the pixels that the triangle covers.
    pub fn area(&self) -> f32 {
        (self.flat[1] - self.flat[0]).perp_dot(self.flat[2] - self.flat[0]).abs()
    }

    /// Place on the mesh of a pixel, or of the closest one that the triangle covers.
    fn place(&self, pixel: Vec2) -> Vec3 {
        let [a, b] = self.inside(pixel);
        let [p, q, r] = self.corners;
        p + (q - p) * a + (r - p) * b
    }

    fn nearest(&self, pixel: Vec2) -> Vec2 {
        let edge = |i: usize| {
            let (from, way) = (self.flat[i], self.flat[(i + 1) % 3] - self.flat[i]);
            from + way * ((pixel - from).dot(way) / way.length_squared().max(1e-12)).clamp(0.0, 1.0)
        };
        let distance = |p: &Vec2| p.distance_squared(pixel);
        [edge(0), edge(1), edge(2)].into_iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap_or(pixel)
    }

    /// Place on the picture of a point of the triangle.
    pub fn pixel(&self, point: Vec3) -> Vec2 {
        let [p, q, r] = self.corners;
        let (u, v, w) = (q - p, r - p, point - p);
        let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
        let area = uu * vv - uv * uv;
        if area <= 0.0 {
            return self.flat[0];
        }
        let a = (vv * w.dot(u) - uv * w.dot(v)) / area;
        let b = (uu * w.dot(v) - uv * w.dot(u)) / area;
        self.flat[0] + (self.flat[1] - self.flat[0]) * a + (self.flat[2] - self.flat[0]) * b
    }
}

/// The surface of a mesh in meters, together with the pixels that show it.
pub struct Canvas {
    pub size: [usize; 2],
    pub triangles: Vec<Triangle>,
    /// Finds triangles by their number.
    pub tree: Bvh,
    /// Triangle that each pixel belongs to.
    owners: Vec<u32>,
    tiles: Vec<Bounds>,
    /// Typical length of a pixel on the surface.
    pub pixel: f32,
}

impl Canvas {
    /// `unit` is the real length of the mesh along each axis.
    pub fn new(mesh: &Mesh, uvs: &Uvs, unit: Vec3, size: [usize; 2]) -> Self {
        let page = Vec2::new(size[0] as f32, size[1] as f32);
        let mut triangles = Vec::with_capacity(mesh.triangle_count());
        for (f, face) in mesh.faces.iter().enumerate() {
            for verts in triangulate(mesh, &face.verts) {
                let corners = verts.map(|v| mesh.positions[v as usize] * unit);
                let flat = verts.map(|v| uvs.at(mesh, f, v) * page);
                triangles.push(Triangle::new(corners, flat, uvs.piece_of[f], f as u32));
            }
        }
        // Every triangle is a face of its own, so the tree tells their numbers.
        let mut loose = Mesh::default();
        for triangle in &triangles {
            let first = loose.positions.len() as u32;
            loose.positions.extend(triangle.corners);
            loose.push_face([first, first + 1, first + 2], 0);
        }
        let (mut real, mut flat) = (0.0, 0.0);
        for Triangle { corners: [a, b, c], flat: [p, q, r], .. } in &triangles {
            real += (b - a).cross(c - a).length();
            flat += (q - p).perp_dot(r - p).abs();
        }
        let owners = own(&triangles, size);
        let mut out = Self {
            size,
            tree: Bvh::new(&loose),
            triangles,
            owners,
            tiles: Vec::new(),
            pixel: (real / flat.max(1e-9)).sqrt().max(1e-9),
        };
        out.tiles = out.measure_tiles();
        out
    }

    fn measure_tiles(&self) -> Vec<Bounds> {
        let columns = self.size[0].div_ceil(TILE);
        let mut tiles = vec![Bounds::EMPTY; columns * self.size[1].div_ceil(TILE)];
        for y in 0..self.size[1] {
            for x in 0..self.size[0] {
                if let Some((_, place)) = self.at(x, y) {
                    let tile = &mut tiles[y / TILE * columns + x / TILE];
                    *tile = tile.union(Bounds { min: place, max: place });
                }
            }
        }
        tiles
    }

    /// Number of the triangle that a pixel shows.
    pub fn owner(&self, x: usize, y: usize) -> Option<usize> {
        let owner = self.owners[y * self.size[0] + x];
        (owner != NOBODY).then_some(owner as usize)
    }

    /// Triangle and place on the surface that a pixel shows.
    pub fn at(&self, x: usize, y: usize) -> Option<(&Triangle, Vec3)> {
        let triangle = self.triangles.get(self.owners[y * self.size[0] + x] as usize)?;
        Some((triangle, triangle.place(Vec2::new(x as f32 + 0.5, y as f32 + 0.5))))
    }

    /// Squares that show something of a box.
    pub fn tiles(&self, area: Bounds) -> Vec<usize> {
        let is_near = |t: &Bounds| t.min.cmple(area.max).all() && t.max.cmpge(area.min).all();
        (0..self.tiles.len()).filter(|&i| is_near(&self.tiles[i])).collect()
    }

    /// Row of pixels at which a square begins.
    pub fn top(&self, tile: usize) -> usize {
        tile / self.size[0].div_ceil(TILE) * TILE
    }

    /// Calls `found` for the column, row and place of every pixel in some squares, or only
    /// of every `step`th one. Pixels and triangles that are not wanted cost nearly nothing.
    pub fn each(
        &self,
        tiles: &[usize],
        step: usize,
        wanted: impl Fn(&Triangle) -> bool,
        mut found: impl FnMut(usize, usize, &dyn Fn() -> Vec3),
    ) {
        let columns = self.size[0].div_ceil(TILE);
        for &tile in tiles {
            let (left, top) = (tile % columns * TILE, self.top(tile));
            for y in (top..(top + TILE).min(self.size[1])).step_by(step) {
                for x in (left..(left + TILE).min(self.size[0])).step_by(step) {
                    let owner = self.owners[y * self.size[0] + x];
                    let Some(triangle) = self.triangles.get(owner as usize).filter(|t| wanted(t)) else { continue };
                    found(x, y, &|| triangle.place(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)));
                }
            }
        }
    }
}

/// Gives every pixel to the triangle that covers it, and then those around the pieces to
/// the closest one.
fn own(triangles: &[Triangle], size: [usize; 2]) -> Vec<u32> {
    let [width, height] = size;
    let page = Vec2::new(width as f32, height as f32);
    let mut owners = vec![NOBODY; width * height];
    for (i, triangle) in triangles.iter().enumerate() {
        let [a, b, c] = triangle.flat;
        let min = a.min(b).min(c).floor().clamp(Vec2::ZERO, page);
        let max = a.max(b).max(c).ceil().clamp(Vec2::ZERO, page);
        for y in min.y as usize..max.y as usize {
            for x in min.x as usize..max.x as usize {
                let owner = &mut owners[y * width + x];
                if *owner == NOBODY && triangle.covers(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                    *owner = i as u32;
                }
            }
        }
    }
    // Pieces between the middles of pixels would get no color at all.
    for (i, triangle) in triangles.iter().enumerate() {
        let middle = (triangle.flat[0] + triangle.flat[1] + triangle.flat[2]) / 3.0;
        let middle = middle.clamp(Vec2::ZERO, page - 1.0);
        let owner = &mut owners[middle.y as usize * width + middle.x as usize];
        if *owner == NOBODY {
            *owner = i as u32;
        }
    }
    let mut border: Vec<usize> = (0..owners.len()).filter(|&i| owners[i] != NOBODY).collect();
    for _ in 0..MARGIN {
        let mut next = Vec::new();
        for i in border {
            let (x, y, owner) = (i % width, i / width, owners[i]);
            for y in y.saturating_sub(1)..(y + 2).min(height) {
                for x in x.saturating_sub(1)..(x + 2).min(width) {
                    let other = y * width + x;
                    if owners[other] == NOBODY {
                        owners[other] = owner;
                        next.push(other);
                    }
                }
            }
        }
        border = next;
    }
    owners
}
