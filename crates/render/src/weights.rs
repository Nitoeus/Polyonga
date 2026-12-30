//! Shows how much a bone moves the model as colors. They come from a strip on a picture,
//! so nothing else has to know about them.

use glam::Vec2;
use polyonga_core::geometry::Uvs;
use polyonga_core::image::Image;
use polyonga_core::palette::{MAX_SWATCHES, Rgb};
use polyonga_core::{Cover, Evaluated, ImageId, Palette, Picture, Swatch};
use std::sync::{Arc, LazyLock};

/// Colors from no weight to all of it. They get brighter all the way, so that they can also
/// be told apart without seeing the hue.
const RAMP: [[f32; 3]; 5] =
    [[62.0, 72.0, 104.0], [112.0, 66.0, 160.0], [204.0, 72.0, 112.0], [246.0, 146.0, 62.0], [253.0, 232.0, 92.0]];
const WIDTH: u32 = 256;
/// Unused part at both ends of the strip, because pictures repeat.
const EDGE: f32 = 0.02;

/// Color of a weight from 0 to 1.
pub fn color(share: f32) -> [u8; 3] {
    let place = share.clamp(0.0, 1.0) * (RAMP.len() - 1) as f32;
    let first = (place as usize).min(RAMP.len() - 2);
    let part = place - first as f32;
    std::array::from_fn(|i| (RAMP[first][i] + (RAMP[first + 1][i] - RAMP[first][i]) * part).round() as u8)
}

static STRIP: LazyLock<Arc<Picture>> = LazyLock::new(|| {
    let mut image = Image::new(WIDTH, 4);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let at = (i as f32 % WIDTH as f32 + 0.5) / WIDTH as f32;
        let [r, g, b] = color((at - EDGE) / (1.0 - 2.0 * EDGE));
        *pixel = [r, g, b, 255];
    }
    Arc::new(Picture::new(ImageId(u32::MAX), "weights", image))
});

/// The strip as a picture on the model.
pub fn cover() -> Cover {
    Cover { picture: STRIP.clone(), repeat: 1.0, is_carried: false }
}

/// Place of a weight on the strip.
pub fn place(share: f32) -> Vec2 {
    Vec2::new(EDGE + share.clamp(0.0, 1.0) * (1.0 - 2.0 * EDGE), 0.5)
}

/// Palette with a dull color to put below the strip, whatever the model is made of.
pub fn palette(palette: &Palette) -> (Palette, u16) {
    let mut out = palette.clone();
    out.swatches.truncate(MAX_SWATCHES - 1);
    let swatch = out.swatches.len() as u16;
    out.swatches.push(Swatch::new("weights", Rgb([128; 3])));
    (out, swatch)
}

/// The same mesh in one color, with places on the strip.
pub fn colored(source: &Evaluated, swatch: u16, uvs: Uvs) -> Arc<Evaluated> {
    let swatches = vec![swatch; source.mesh.faces.len()];
    let mut out = Evaluated::finished(source.mesh.clone(), swatches, source.normals.clone());
    out.uvs = Some(uvs);
    Arc::new(out)
}
