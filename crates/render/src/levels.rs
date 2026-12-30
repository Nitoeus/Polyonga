//! Smaller copies of pictures, for surfaces that are far away.

use polyonga_core::geometry::paint::Area;
use polyonga_core::image::Image;
use std::sync::LazyLock;

/// Light for each sRGB value.
static LIGHT: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| crate::frame_data::linear([i as f32 / 255.0; 3])[0]));

/// sRGB value for each of 65,536 steps of light.
static SRGB: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let srgb = |c: f32| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (0..=u16::MAX).map(|i| (srgb(f32::from(i) / 65535.0) * 255.0).round() as u8).collect()
});

fn to_srgb(light: f32) -> u8 {
    SRGB[(light * 65535.0 + 0.5) as usize]
}

/// The whole picture as an area.
pub fn all(image: &Image) -> Area {
    Area { min: [0; 2], max: image.size() }
}

/// Copies an area with colors that are weakened by their transparency, so that clear
/// pixels do not bleed into others.
pub fn weigh(pixels: &[[u8; 4]], out: &mut Image, area: Area) {
    let width = out.width as usize;
    let to = out.rgba.as_chunks_mut::<4>().0;
    for y in area.min[1]..area.max[1] {
        let row = y * width + area.min[0]..y * width + area.max[0];
        for (to, &from) in to[row.clone()].iter_mut().zip(&pixels[row]) {
            *to = from;
            if from[3] < 255 {
                let alpha = f32::from(from[3]) / 255.0;
                to[..3].iter_mut().for_each(|c| *c = to_srgb(LIGHT[usize::from(*c)] * alpha));
            }
        }
    }
}

pub fn half_size(image: &Image) -> Image {
    Image::new((image.width / 2).max(1), (image.height / 2).max(1))
}

/// Draws an area of a picture with half the size. Returns where that is in `out`.
pub fn halve(image: &Image, out: &mut Image, area: Area) -> Area {
    let from = image.pixels();
    let [width, height] = image.size();
    let size = out.size();
    let min = std::array::from_fn(|i| (area.min[i] / 2).min(size[i] - 1));
    let max = std::array::from_fn(|i| area.max[i].div_ceil(2).clamp(min[i] + 1, size[i]));
    let to = out.rgba.as_chunks_mut::<4>().0;
    for row in min[1]..max[1] {
        for column in min[0]..max[0] {
            let (x, y) = (column * 2, row * 2);
            let (right, below) = ((x + 1).min(width - 1), (y + 1).min(height - 1));
            let four = [(x, y), (right, y), (x, below), (right, below)].map(|(x, y)| from[y * width + x]);
            to[row * size[0] + column] = if four.iter().all(|p| *p == four[0]) { four[0] } else { average(four) };
        }
    }
    Area { min, max }
}

fn average(four: [[u8; 4]; 4]) -> [u8; 4] {
    let color = |c: usize| to_srgb(four.iter().map(|p| LIGHT[usize::from(p[c])]).sum::<f32>() / 4.0);
    let alpha = (four.iter().map(|p| u32::from(p[3])).sum::<u32>() + 2) / 4;
    [color(0), color(1), color(2), alpha as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn half(image: &Image) -> Image {
        let mut out = half_size(image);
        assert_eq!(halve(image, &mut out, all(image)), all(&out));
        out
    }

    fn weighted(image: &Image) -> Image {
        let mut out = image.clone();
        weigh(image.pixels(), &mut out, all(image));
        out
    }

    #[test]
    fn a_changed_area_is_enough() {
        for size in [[13, 7], [16, 16], [5, 1]] {
            let old = Image::new(size[0], size[1]);
            let mut new = old.clone();
            let area = Area { min: [3, 0], max: [5, (size[1] as usize).min(4)] };
            for y in area.min[1]..area.max[1] {
                for x in area.min[0]..area.max[0] {
                    let i = (y * size[0] as usize + x) * 4;
                    new.rgba[i..i + 4].copy_from_slice(&[200, x as u8 * 9, y as u8 * 50, 255]);
                }
            }
            let (mut small, wanted) = (half(&old), half(&new));
            halve(&new, &mut small, area);
            assert_eq!(small, wanted, "{size:?}");
        }
    }

    #[test]
    fn smaller_copies_keep_their_brightness() {
        let mut image = Image::new(3, 2);
        image.rgba = [[255, 0, 10, 255], [0, 0, 10, 255], [9, 9, 9, 255]].concat().repeat(2);
        let small = half(&image);
        assert_eq!((small.width, small.height), (1, 1));
        // Half of the light is 188, not 128.
        assert_eq!(small.rgba, [188, 0, 10, 255]);
        let gray: Vec<u8> = (0..=255u8).flat_map(|i| [i, i, i, 255]).collect();
        let gray = Image { width: 256, height: 1, rgba: gray };
        assert_eq!(weighted(&gray), gray);
        assert!((0..=255u8).all(|i| to_srgb(LIGHT[usize::from(i)]) == i));
        let clear = Image { width: 1, height: 1, rgba: vec![200, 100, 50, 0] };
        assert_eq!(weighted(&clear).rgba, [0; 4]);
    }
}
