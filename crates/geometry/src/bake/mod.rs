//! Writes the colors of a surface, and the shadows in its corners, into one picture.

mod light;
mod progress;
mod shadow;

pub use progress::Progress;
pub use shadow::Shadow;

use crate::mesh::Mesh;
use crate::paint::{Canvas, Pixel};
use crate::triangulate::triangulate;
use crate::unwrap::Uvs;
use glam::{Vec2, Vec3, Vec4};
use light::{linear, srgb};
use progress::each_row;

/// Most samples along each side of a pixel, for pictures that are finer than the new one.
const MAX_SAMPLES: f32 = 8.0;

/// How a face looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub color: [u8; 3],
    /// Picture on top of the color.
    pub sheet: Option<usize>,
    /// Faces that glow do not get any shadow.
    pub glows: bool,
    /// Light goes through this face.
    pub is_clear: bool,
}

/// A picture that covers faces.
pub struct Sheet<'a> {
    pub size: [usize; 2],
    pub pixels: &'a [Pixel],
}

pub struct Bake<'a> {
    pub mesh: &'a Mesh,
    /// Places on the new picture.
    pub uvs: &'a Uvs,
    pub size: [usize; 2],
    /// One for each face.
    pub looks: &'a [Look],
    pub sheets: &'a [Sheet<'a>],
    /// Places on the old pictures, one for every corner of every face.
    pub corners: &'a [Vec2],
    pub shadow: Option<Shadow>,
}

pub struct Baked {
    pub pixels: Vec<Pixel>,
    /// Pixels along one meter of the surface.
    pub density: f32,
}

/// A triangle on the old picture, in pixels.
struct Source {
    corners: [Vec2; 3],
    samples: usize,
}

impl Bake<'_> {
    /// `None` when it was stopped.
    pub fn run(&self, progress: &Progress) -> Option<Baked> {
        let canvas = Canvas::new(self.mesh, self.uvs, Vec3::ONE, self.size);
        progress.set(0.15)?;
        let light = match self.shadow {
            Some(shadow) => shadow.cast(
                &canvas,
                |triangle| !self.looks[canvas.triangles[triangle].face as usize].is_clear,
                progress,
            )?,
            None => vec![1.0; self.size[0] * self.size[1]],
        };
        let sources = self.sources(&canvas);
        let mut colors = vec![Vec4::ZERO; light.len()];
        each_row(&mut colors, self.size[0], progress, 0.9..1.0, |y, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let Some(triangle) = canvas.owner(x, y) else { continue };
                let look = &self.looks[canvas.triangles[triangle].face as usize];
                let light = if look.glows { 1.0 } else { light[y * self.size[0] + x] };
                let color = self.color(&canvas, triangle, look, &sources[triangle], [x, y]);
                *out = (color * light).extend(1.0);
            }
        })?;
        // The space between the pieces gets the average, so that small copies of the picture
        // do not get darker at the borders.
        let sum: Vec4 = colors.iter().sum();
        let rest = (sum / sum.w.max(1.0)).truncate();
        let pixel = |c: &Vec4| {
            let [r, g, b] = srgb(if c.w > 0.0 { c.truncate() } else { rest });
            [r, g, b, 255]
        };
        Some(Baked { pixels: colors.iter().map(pixel).collect(), density: 1.0 / canvas.pixel })
    }

    /// The same triangles in the same order as on the canvas.
    fn sources(&self, canvas: &Canvas) -> Vec<Source> {
        let mut out = Vec::with_capacity(canvas.triangles.len());
        for (f, face) in self.mesh.faces.iter().enumerate() {
            let size = self.looks[f].sheet.map_or(Vec2::ONE, |s| {
                let [width, height] = self.sheets[s].size;
                Vec2::new(width as f32, height as f32)
            });
            for verts in triangulate(self.mesh, &face.verts) {
                let corners = verts.map(|v| self.corners[self.uvs.corner(self.mesh, f, v)] * size);
                let area = (corners[1] - corners[0]).perp_dot(corners[2] - corners[0]).abs();
                let fineness = (area / canvas.triangles[out.len()].area().max(1e-6)).sqrt();
                out.push(Source { corners, samples: fineness.ceil().clamp(1.0, MAX_SAMPLES) as usize });
            }
        }
        out
    }

    fn color(&self, canvas: &Canvas, triangle: usize, look: &Look, source: &Source, [x, y]: [usize; 2]) -> Vec3 {
        let below = linear(look.color);
        let Some(sheet) = look.sheet.map(|s| &self.sheets[s]) else { return below };
        let [a, b, c] = source.corners;
        let mut sum = Vec4::ZERO;
        for i in 0..source.samples * source.samples {
            let part = |i: usize| (i as f32 + 0.5) / source.samples as f32;
            let place = Vec2::new(x as f32 + part(i % source.samples), y as f32 + part(i / source.samples));
            let [u, v] = canvas.triangles[triangle].inside(place);
            sum += sheet.at(a + (b - a) * u + (c - a) * v);
        }
        let color = sum / (source.samples * source.samples) as f32;
        color.truncate() + below * (1.0 - color.w)
    }
}

impl Sheet<'_> {
    /// Light between the middles of four pixels, weakened by its transparency. The picture
    /// goes on where it ends.
    fn at(&self, place: Vec2) -> Vec4 {
        let place = place - 0.5;
        let low = place.floor();
        let part = place - low;
        let [width, height] = self.size;
        let wrap = |v: f32, size: usize| (v as i64).rem_euclid(size as i64) as usize;
        let (x, y) = (wrap(low.x, width), wrap(low.y, height));
        let (right, down) = ((x + 1) % width, (y + 1) % height);
        let color = |x: usize, y: usize| {
            let [r, g, b, alpha] = self.pixels[y * width + x];
            let alpha = f32::from(alpha) / 255.0;
            (linear([r, g, b]) * alpha).extend(alpha)
        };
        let row = |y: usize| color(x, y).lerp(color(right, y), part.x);
        row(y).lerp(row(down), part.y)
    }
}
