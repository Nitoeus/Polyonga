//! Pictures of a surface for model files, which all know only one picture per material.

use polyonga_core::image::Image;
use polyonga_core::palette::Rgb;
use polyonga_core::{Cover, Swatch};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Most letters of a picture's own name in the name of its file, and of the whole name, which
/// systems limit.
const MAX_NAME: usize = 60;
const MAX_LENGTH: usize = 230;

/// Tells files of pictures apart.
pub(crate) type Key = (usize, Option<u16>);

/// A picture as it is written, with its name without an ending.
#[derive(Clone)]
pub(crate) struct Saved {
    pub name: String,
    pub png: Vec<u8>,
}

/// The pictures of a model, which has the same ones in its versions for far away.
#[derive(Default)]
pub(crate) struct Pictures {
    /// Name of the model, which the names of all pictures begin with.
    pub model: String,
    pub saved: BTreeMap<Key, Saved>,
}

impl Pictures {
    pub fn of(model: &str) -> Self {
        Self { model: model.to_owned(), saved: BTreeMap::new() }
    }

    /// A name that every system and program takes. Others can have the same.
    pub fn name(&self, cover: &Cover) -> String {
        let name = &cover.picture.name;
        let room = MAX_LENGTH.saturating_sub(self.model.chars().count()).clamp(1, MAX_NAME);
        let own: String = name.strip_suffix(".png").unwrap_or(name).chars().take(room).collect();
        let is_fine = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
        format!("{}_{own}", self.model).chars().map(|c| if is_fine(c) { c } else { '_' }).collect()
    }
}

/// Tells pictures apart. Paint that was moved to another surface still has its old number.
pub(crate) fn address(cover: &Cover) -> usize {
    Arc::as_ptr(&cover.picture) as usize
}

/// Pictures that are see-through get a file for every color below them.
pub(crate) fn key(cover: &Cover, swatch: u16) -> Key {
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
