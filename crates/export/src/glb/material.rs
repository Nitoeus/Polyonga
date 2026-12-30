//! Palette swatches and pictures as materials.

use super::writer::Writer;
use polyonga_core::image::Image;
use polyonga_core::palette::Rgb;
use polyonga_core::{Cover, Swatch};
use serde_json::json;
use std::sync::Arc;

impl Writer {
    /// Number of the picture, with `swatch` shining through where it is clear.
    fn image(&mut self, cover: &Cover, index: u16, swatch: &Swatch) -> Result<usize, String> {
        let picture = &cover.picture;
        let is_opaque = picture.image.is_opaque();
        let key = (address(cover), (!is_opaque).then_some(index));
        if let Some(&i) = self.image_index.get(&key) {
            return Ok(i);
        }
        let mixed = if is_opaque { None } else { Some(over(&picture.image, swatch).to_png()?) };
        let png = match &mixed {
            Some(png) => png,
            None => picture.png()?,
        };
        self.views.push(json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": png.len() }));
        self.bin.extend_from_slice(png);
        // Numbers have to begin at a multiple of 4.
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        self.images.push(json!({
            "name": picture.name, "mimeType": "image/png", "bufferView": self.views.len() - 1,
        }));
        self.image_index.insert(key, self.images.len() - 1);
        Ok(self.images.len() - 1)
    }

    pub(super) fn material(&mut self, index: u16, swatch: &Swatch, cover: Option<&Cover>) -> Result<usize, String> {
        let key = (index, cover.map(address));
        if let Some(&i) = self.material_index.get(&key) {
            return Ok(i);
        }
        let texture = cover.map(|c| self.image(c, index, swatch)).transpose()?;
        // The picture already contains the color.
        let [r, g, b] = if texture.is_some() { [1.0; 3] } else { swatch.color.linear() };
        let mut material = json!({
            "name": swatch.name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [r, g, b, swatch.opacity],
                "metallicFactor": swatch.metallic,
                "roughnessFactor": swatch.roughness,
            },
        });
        if swatch.emissive > 0.0 {
            material["emissiveFactor"] = json!([r, g, b].map(|c| (c * swatch.emissive).min(1.0)));
        }
        if let Some(texture) = texture {
            material["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": texture });
            if swatch.emissive > 0.0 {
                material["emissiveTexture"] = json!({ "index": texture });
            }
        }
        if !swatch.is_solid() {
            material["alphaMode"] = json!("BLEND");
        }
        self.materials.push(material);
        self.material_index.insert(key, self.materials.len() - 1);
        Ok(self.materials.len() - 1)
    }

    /// For collision shapes, so that programs that do not know them show nothing.
    pub(super) fn hidden_material(&mut self) -> usize {
        *self.hidden.get_or_insert_with(|| {
            self.materials.push(json!({
                "name": "collision",
                "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 0.0] },
                "alphaMode": "MASK",
            }));
            self.materials.len() - 1
        })
    }
}

/// Tells pictures apart. Paint that was moved to another surface still has its old number.
fn address(cover: &Cover) -> usize {
    Arc::as_ptr(&cover.picture) as usize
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
