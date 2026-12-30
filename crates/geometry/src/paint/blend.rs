//! Mixing of pixels with straight alpha, and the soft copy that the smooth brush needs.

use super::canvas::{Canvas, Triangle};
use crate::mesh::Bounds;
use glam::{IVec3, Vec3, Vec4};

pub type Pixel = [u8; 4];

/// Color weakened by its transparency, so that clear pixels do not count.
pub fn weighted([r, g, b, a]: Pixel) -> Vec4 {
    let alpha = f32::from(a) / 255.0;
    (Vec3::new(r.into(), g.into(), b.into()) * alpha).extend(alpha)
}

pub fn pixel(weighted: Vec4) -> Pixel {
    if weighted.w < 0.5 / 255.0 {
        return [0; 4];
    }
    let [r, g, b] = (weighted.truncate() / weighted.w).to_array().map(|c| (c + 0.5) as u8);
    [r, g, b, (weighted.w * 255.0 + 0.5) as u8]
}

/// A color laid over a pixel.
pub fn over(below: Pixel, [r, g, b]: [u8; 3], amount: f32) -> Pixel {
    if amount >= 1.0 {
        return [r, g, b, 255];
    }
    let top = Vec4::new(r.into(), g.into(), b.into(), 1.0);
    pixel(weighted(below) * (1.0 - amount) + top * amount)
}

pub fn mix(a: Pixel, b: Vec4, amount: f32) -> Pixel {
    pixel(weighted(a).lerp(b, amount))
}

/// Takes away the color, but keeps it for a pixel that is only partly erased.
pub fn erase([r, g, b, a]: Pixel, amount: f32) -> Pixel {
    let alpha = (f32::from(a) * (1.0 - amount) + 0.5) as u8;
    if alpha == 0 { [0; 4] } else { [r, g, b, alpha] }
}

/// Average colors in small cubes of space. Pieces that are far apart on the picture mix
/// where they touch on the model, so no seam appears.
pub struct Haze {
    first: IVec3,
    size: IVec3,
    cell: f32,
    /// Sum of the colors and of their weights.
    sums: Vec<(Vec4, f32)>,
}

impl Haze {
    /// The cubes have fixed places in the world, so that neighboring areas agree.
    pub fn new(canvas: &Canvas, pixels: &[Pixel], area: Bounds, cell: f32, wanted: impl Fn(&Triangle) -> bool) -> Self {
        let reach = Vec3::splat(cell * 2.0);
        let area = Bounds { min: area.min - reach, max: area.max + reach };
        let first = (area.min / cell).floor().as_ivec3();
        let size = (area.max / cell).floor().as_ivec3() - first + 2;
        let sums = vec![(Vec4::ZERO, 0.0); size.element_product() as usize];
        let mut out = Self { first, size, cell, sums };
        // A few pixels tell the average of a large cube just as well.
        let step = ((cell / canvas.pixel / 6.0) as usize).clamp(1, 4);
        canvas.each(&canvas.tiles(area), step, wanted, |x, y, place| {
            let place = place();
            if !(place.cmpge(area.min).all() && place.cmple(area.max).all()) {
                return;
            }
            let color = weighted(pixels[y * canvas.size[0] + x]);
            for (i, weight) in out.corners(place) {
                let sum = &mut out.sums[i];
                *sum = (sum.0 + color * weight, sum.1 + weight);
            }
        });
        out
    }

    /// The eight cubes around a place and how close they are.
    fn corners(&self, place: Vec3) -> [(usize, f32); 8] {
        let at = place / self.cell;
        let low = at.floor();
        let part = at - low;
        let low = (low.as_ivec3() - self.first).clamp(IVec3::ZERO, self.size - 2);
        std::array::from_fn(|i| {
            let step = IVec3::new(i as i32 & 1, i as i32 >> 1 & 1, i as i32 >> 2);
            let at = low + step;
            let near = (Vec3::ONE - step.as_vec3() - part).abs().element_product();
            (((at.z * self.size.y + at.y) * self.size.x + at.x) as usize, near)
        })
    }

    pub fn color(&self, place: Vec3) -> Vec4 {
        let (mut sum, mut total) = (Vec4::ZERO, 0.0);
        for (i, weight) in self.corners(place) {
            let (color, count) = self.sums[i];
            if count > 0.0 {
                sum += color / count * weight;
                total += weight;
            }
        }
        if total > 0.0 { sum / total } else { Vec4::ZERO }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_pixels_give_no_color() {
        assert_eq!(over([0; 4], [200, 100, 50], 0.5), [200, 100, 50, 128]);
        assert_eq!(over([10, 20, 30, 255], [200, 100, 50], 1.0), [200, 100, 50, 255]);
        assert_eq!(over([10, 20, 30, 255], [200, 100, 50], 0.0), [10, 20, 30, 255]);
        assert_eq!(erase([10, 20, 30, 255], 1.0), [0; 4]);
        assert_eq!(erase([10, 20, 30, 200], 0.5), [10, 20, 30, 100]);
        assert_eq!(mix([255, 0, 0, 255], Vec4::ZERO, 0.5), [255, 0, 0, 128]);
        for a in 1..=255 {
            assert_eq!(pixel(weighted([7, 99, 250, a])), [7, 99, 250, a]);
        }
    }
}
