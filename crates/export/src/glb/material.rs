//! Palette swatches and pictures as materials.

use super::writer::Writer;
use crate::picture;
use polyonga_core::{Cover, Swatch};
use serde_json::json;

impl Writer {
    /// Number of the picture, with `swatch` shining through where it is clear.
    fn image(&mut self, cover: &Cover, index: u16, swatch: &Swatch) -> Result<usize, String> {
        let key = picture::key(cover, index);
        if let Some(&i) = self.image_index.get(&key) {
            return Ok(i);
        }
        let png = picture::png(cover, swatch)?;
        self.views.push(json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": png.len() }));
        self.bin.extend_from_slice(&png);
        // Numbers have to begin at a multiple of 4.
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        self.images.push(json!({
            "name": cover.picture.name, "mimeType": "image/png", "bufferView": self.views.len() - 1,
        }));
        self.image_index.insert(key, self.images.len() - 1);
        Ok(self.images.len() - 1)
    }

    pub(super) fn material(&mut self, index: u16, swatch: &Swatch, cover: Option<&Cover>) -> Result<usize, String> {
        let key = (index, cover.map(picture::address));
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
