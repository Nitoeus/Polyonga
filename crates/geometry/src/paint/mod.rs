//! Painting a picture directly on a mesh.

mod blend;
mod canvas;
mod carry;

pub use blend::Pixel;
pub use canvas::Canvas;
pub use carry::carry;

use crate::mesh::{Bounds, Mesh};
use crate::symmetry::Plane;
use crate::unwrap::Uvs;
use blend::{Haze, erase, mix, over};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Faces that look away further than this from the touched place are not painted, which
/// keeps the other side of thin walls clean.
const AWAY: f32 = -0.3;
/// Size of the areas that the smooth brush mixes, as a part of its radius.
const HAZE: f32 = 0.33;
/// A thread has to get at least this many squares of pixels, or starting it costs more
/// than it saves.
const SHARE: usize = 150;
const MAX_THREADS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintTool {
    #[default]
    Brush,
    /// Colors the clicked piece at once.
    Fill,
    Smooth,
    Erase,
}

impl PaintTool {
    pub const ALL: [Self; 4] = [Self::Brush, Self::Fill, Self::Smooth, Self::Erase];

    pub fn kind(self) -> &'static str {
        match self {
            Self::Brush => "brush",
            Self::Fill => "fill",
            Self::Smooth => "smooth",
            Self::Erase => "erase",
        }
    }

    /// Whether it puts the chosen color on the surface.
    pub fn has_color(self) -> bool {
        matches!(self, Self::Brush | Self::Fill)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub tool: PaintTool,
    pub color: [u8; 3],
    /// In meters.
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// Part of the radius over which the edge fades out, from 0 to 1.
    pub softness: f32,
    /// Repeats everything on the other side.
    pub plane: Option<Plane>,
}

/// A place on the surface, in the space of the mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub place: Vec3,
    pub normal: Vec3,
    triangle: usize,
}

/// Rectangle of pixels; the end is not part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub min: [usize; 2],
    pub max: [usize; 2],
}

impl Area {
    fn add(area: &mut Option<Self>, x: usize, y: usize) {
        let own = area.get_or_insert(Self { min: [x, y], max: [x + 1, y + 1] });
        own.min = [own.min[0].min(x), own.min[1].min(y)];
        own.max = [own.max[0].max(x + 1), own.max[1].max(y + 1)];
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }

    /// Pixels of each row in a picture of this width.
    fn rows(self, width: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
        (self.min[1]..self.max[1]).map(move |y| y * width + self.min[0]..y * width + self.max[0])
    }
}

/// A picture that is being painted, with everything that finds its pixels quickly.
pub struct Painter {
    canvas: Canvas,
    unit: Vec3,
    pixels: Vec<Pixel>,
    /// The picture without the current stroke.
    before: Vec<Pixel>,
    /// How strongly the current stroke touched each pixel. Crossing its own way therefore
    /// does not make a stroke stronger.
    touched: Vec<u8>,
    stroke: Option<Area>,
    changes: Option<Area>,
}

impl Painter {
    /// `unit` is the real length of the mesh along each axis.
    pub fn new(mesh: &Mesh, uvs: &Uvs, unit: Vec3, size: [usize; 2], pixels: Vec<Pixel>) -> Self {
        let unit = unit.abs().max(Vec3::splat(1e-6));
        let canvas = Canvas::new(mesh, uvs, unit, size);
        let (before, touched) = (pixels.clone(), vec![0; pixels.len()]);
        Self { canvas, unit, pixels, before, touched, stroke: None, changes: None }
    }

    pub fn pixels(&self) -> &[Pixel] {
        &self.pixels
    }

    fn spot(&self, triangle: usize, place: Vec3) -> Spot {
        Spot { place: place / self.unit, normal: self.canvas.triangles[triangle].normal, triangle }
    }

    /// Place on a ray, in the space of the mesh.
    pub fn hit(&self, origin: Vec3, dir: Vec3) -> Option<Spot> {
        let (origin, dir) = (origin * self.unit, dir * self.unit);
        let (distance, triangle) = self.canvas.tree.hit(origin, dir)?;
        Some(self.spot(triangle, origin + dir * distance))
    }

    /// Place of the surface that is closest to a point.
    pub fn closest(&self, point: Vec3) -> Option<Spot> {
        let near = self.canvas.tree.nearest(point * self.unit, None, |_| 0.0)?;
        Some(self.spot(near.face, near.point))
    }

    pub fn color_at(&self, spot: &Spot) -> Pixel {
        let at = self.canvas.triangles[spot.triangle].pixel(spot.place * self.unit);
        let [x, y] = [(at.x, self.canvas.size[0]), (at.y, self.canvas.size[1])]
            .map(|(at, size)| (at.max(0.0) as usize).min(size - 1));
        self.pixels[y * self.canvas.size[0] + x]
    }

    /// Face of the mesh that a place is on.
    pub fn face(&self, spot: &Spot) -> usize {
        self.canvas.triangles[spot.triangle].face as usize
    }

    /// Paints the way between two places, which may be the same one.
    pub fn stroke(&mut self, paint: &Paint, from: &Spot, to: &Spot) {
        self.way(paint, [from.place, to.place], [from.normal, to.normal]);
        if let Some(plane) = paint.plane {
            let flip = |n: Vec3| n - plane.axis.vec() * (2.0 * plane.axis.vec().dot(n));
            let places = [from.place, to.place].map(|p| plane.mirror(p));
            self.way(paint, places, [flip(from.normal), flip(to.normal)]);
        }
    }

    fn way(&mut self, paint: &Paint, places: [Vec3; 2], normals: [Vec3; 2]) {
        let [from, to] = places.map(|p| p * self.unit);
        // Smoothing looks at a box around the way, which has to stay small.
        let parts = ((to - from).length() / (paint.radius * 4.0)).ceil().clamp(1.0, 64.0) as usize;
        for i in 0..parts {
            let at = |i: usize| i as f32 / parts as f32;
            let ends = [i, i + 1].map(|i| from.lerp(to, at(i)));
            let looks = [i, i + 1].map(|i| normals[0].lerp(normals[1], at(i)).normalize_or(normals[1]));
            self.part(paint, ends, looks);
        }
    }

    fn part(&mut self, paint: &Paint, [from, to]: [Vec3; 2], [look, last]: [Vec3; 2]) {
        // A brush smaller than a pixel would fall between two of them.
        let radius = paint.radius.max(self.canvas.pixel * 0.75);
        let fade = (radius * paint.softness).max(self.canvas.pixel.min(radius));
        let area = Bounds { min: from.min(to) - radius, max: from.max(to) + radius };
        let normal = (look + last).normalize_or(last);
        let wanted = move |t: &canvas::Triangle| t.normal.dot(normal) > AWAY;
        let cell = (radius * HAZE).max(self.canvas.pixel * 1.5);
        let haze = (paint.tool == PaintTool::Smooth).then(|| Haze::new(&self.canvas, &self.before, area, cell, wanted));
        let way = to - from;
        let length = way.length_squared().max(1e-12);
        self.change(area, wanted, |touched, below, place| {
            // Nothing can touch these pixels more.
            if touched == u8::MAX {
                return None;
            }
            let place = place();
            let on_way = from + way * ((place - from).dot(way) / length).clamp(0.0, 1.0);
            let inside = ((radius - place.distance(on_way)) / fade).clamp(0.0, 1.0);
            let weight = (inside * inside * (3.0 - 2.0 * inside) * 255.0).round() as u8;
            if weight <= touched {
                return None;
            }
            let amount = f32::from(weight) / 255.0 * paint.strength;
            let color = match (paint.tool, &haze) {
                (PaintTool::Smooth, Some(haze)) => mix(below, haze.color(place), amount),
                (PaintTool::Erase, _) => erase(below, amount),
                _ => over(below, paint.color, amount),
            };
            Some((weight, color))
        });
    }

    /// Gives pixels in a box a new weight and color. `new` gets the old weight, the color
    /// before the stroke, and the place on the surface.
    fn change(
        &mut self,
        area: Bounds,
        wanted: impl Fn(&canvas::Triangle) -> bool + Copy + Send + Sync,
        new: impl Fn(u8, Pixel, &dyn Fn() -> Vec3) -> Option<(u8, Pixel)> + Sync,
    ) {
        let Self { canvas, pixels, before, touched, .. } = self;
        let (canvas, before, new) = (&*canvas, &*before, &new);
        let width = canvas.size[0];
        let run = move |tiles: &[usize], top: usize, pixels: &mut [Pixel], touched: &mut [u8]| {
            let mut changed = None;
            canvas.each(tiles, 1, wanted, |x, y, place| {
                let i = (y - top) * width + x;
                if let Some((weight, color)) = new(touched[i], before[y * width + x], place) {
                    (touched[i], pixels[i]) = (weight, color);
                    Area::add(&mut changed, x, y);
                }
            });
            changed
        };
        let tiles = canvas.tiles(area);
        let changed = std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            let (mut tiles, mut top, mut pixels, mut touched) = (&tiles[..], 0, &mut pixels[..], &mut touched[..]);
            for left in (1..=(tiles.len() / SHARE).clamp(1, MAX_THREADS)).rev() {
                // Threads share the picture by rows, so squares of one row stay together.
                let last = tiles.get((tiles.len() / left).max(1) - 1).map_or(top, |&t| canvas.top(t));
                let own = tiles.partition_point(|&t| canvas.top(t) <= last);
                let end = tiles.get(own).map_or(canvas.size[1], |&t| canvas.top(t));
                let (now, rest) = tiles.split_at(own);
                let (own_pixels, rest_pixels) = pixels.split_at_mut((end - top) * width);
                let (own_touched, rest_touched) = touched.split_at_mut((end - top) * width);
                let first = top;
                (tiles, top, pixels, touched) = (rest, end, rest_pixels, rest_touched);
                if tiles.is_empty() {
                    // This thread takes the last share itself.
                    let own = run(now, first, own_pixels, own_touched);
                    let others = jobs.into_iter().map(|job: std::thread::ScopedJoinHandle<_>| job.join());
                    let others = others.filter_map(|changed| changed.unwrap_or_else(|e| std::panic::resume_unwind(e)));
                    return others.chain(own).reduce(Area::union);
                }
                jobs.push(scope.spawn(move || run(now, first, own_pixels, own_touched)));
            }
            None
        });
        let add = |old: Option<Area>| old.into_iter().chain(changed).reduce(Area::union);
        (self.stroke, self.changes) = (add(self.stroke), add(self.changes));
    }

    /// Colors the piece around a place, or all of them.
    pub fn fill(&mut self, paint: &Paint, spot: &Spot, everything: bool) {
        let mirrored = paint.plane.and_then(|plane| self.closest(plane.mirror(spot.place)));
        let pieces = [Some(*spot), mirrored].map(|s| s.map(|s| self.canvas.triangles[s.triangle].piece));
        let everywhere = Bounds { min: Vec3::NEG_INFINITY, max: Vec3::INFINITY };
        let wanted = |t: &canvas::Triangle| everything || pieces.contains(&Some(t.piece));
        self.change(everywhere, wanted, |_, below, _| Some((u8::MAX, over(below, paint.color, paint.strength))));
    }

    /// Pixels that changed since the last call.
    pub fn take_changes(&mut self) -> Option<Area> {
        self.changes.take()
    }

    /// Ends a stroke. False when it changed nothing.
    pub fn finish(&mut self) -> bool {
        let Some(area) = self.stroke.take() else { return false };
        for row in area.rows(self.canvas.size[0]) {
            self.before[row.clone()].copy_from_slice(&self.pixels[row.clone()]);
            self.touched[row].fill(0);
        }
        true
    }

    /// Takes the current stroke back.
    pub fn cancel(&mut self) {
        let Some(area) = self.stroke.take() else { return };
        for row in area.rows(self.canvas.size[0]) {
            self.pixels[row.clone()].copy_from_slice(&self.before[row.clone()]);
            self.touched[row].fill(0);
        }
        self.changes = Some(self.changes.map_or(area, |c| c.union(area)));
    }
}
