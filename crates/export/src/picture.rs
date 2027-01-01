//! Pictures of a surface for model files, which all know only one picture per material.

use polyonga_core::image::Image;
use polyonga_core::palette::Rgb;
use polyonga_core::{Cover, Swatch};
use std::borrow::Cow;
use std::sync::Arc;

/// Tells pictures apart. Paint that was moved to another surface still has its old number.
pub(crate) fn address(cover: &Cover) -> usize {
    Arc::as_ptr(&cover.picture) as usize
}

/// Tells files of pictures apart: those that are see-through get one for every color below them.
pub(crate) fn key(cover: &Cover, swatch: u16) -> (usize, Option<u16>) {
    (address(cover), (!cover.picture.image.is_opaque()).then_some(swatch))
}

/// The picture as a PNG file, with the color of `swatch` shining through where it is clear.
pub(crate) fn png<'a>(cover: &'a Cover, swatch: &Swatch) -> Result<Cow<'a, [u8]>, String> {
    let picture = &cover.picture;
    if picture.image.is_opaque() {
        return Ok(Cow::Borrowed(picture.png()?));
    }
    Ok(Cow::Owned(over(&picture.image, swatch).to_png()?))
}

/// The picture on top of a color, mixed like light.
fn over(image: &Image, swatch: &Swatch) -> Image {
    let below = swatch.color.linear();
    let light = |c: u8| Rgb([c; 3]).linear()[0];
    let mut out = image.clone();
    for pixel in out.rgba.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]) / 255.0;
        let mixed = Rgb::from_linear(std::array::from_fn(|c| light(pixel[c]) * alpha + below[c] * (1.0 - alpha)));
        pixel[..3].copy_from_slice(&mixed.0);
        pixel[3] = 255;
    }
    out
}
