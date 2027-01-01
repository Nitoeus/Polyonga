//! Palette swatches and pictures as materials. FBX has no roughness and no metal, but the
//! programs agree on the settings that stand for them.

use super::Scene;
use super::node::Node;
use super::setting::{choice, color, flag, number, text};
use crate::picture::{self, Saved};
use polyonga_core::{Cover, Swatch};

/// Name of the places on the pictures.
pub(super) const UV_NAME: &str = "UVMap";

/// How a surface looks.
struct Look {
    color: [f32; 3],
    metallic: f32,
    roughness: f32,
    glow: f32,
    opacity: f32,
}

impl Scene {
    pub(super) fn material(&mut self, index: u16, swatch: &Swatch, cover: Option<&Cover>) -> Result<i64, String> {
        let key = (index, cover.map(picture::address));
        if let Some(&id) = self.materials.get(&key) {
            return Ok(id);
        }
        let texture = cover.map(|c| self.texture(c, index, swatch)).transpose()?;
        let look = Look {
            // The picture already contains the color.
            color: if texture.is_some() { [1.0; 3] } else { swatch.color.linear() },
            metallic: swatch.metallic,
            roughness: swatch.roughness,
            glow: swatch.emissive,
            opacity: swatch.opacity,
        };
        let id = self.look(&swatch.name, &look);
        if let Some(texture) = texture {
            self.link_to(texture, id, "DiffuseColor");
            if swatch.emissive > 0.0 {
                self.link_to(texture, id, "EmissiveColor");
            }
        }
        self.materials.insert(key, id);
        Ok(id)
    }

    /// For collision shapes, so that programs that do not know them show nothing.
    pub(super) fn hidden_material(&mut self) -> i64 {
        if let Some(id) = self.hidden {
            return id;
        }
        let look = Look { color: [1.0; 3], metallic: 0.0, roughness: 1.0, glow: 0.0, opacity: 0.0 };
        let id = self.look("collision", &look);
        self.hidden = Some(id);
        id
    }

    fn look(&mut self, name: &str, look: &Look) -> i64 {
        let name = self.unique(name);
        let (clear, shine) = (1.0 - look.opacity, ((1.0 - look.roughness) * 10.0).powi(2));
        let settings = [
            text("ShadingModel", "Phong"),
            color("DiffuseColor", look.color),
            number("DiffuseFactor", 1.0),
            color("AmbientColor", [0.0; 3]),
            color("EmissiveColor", if look.glow > 0.0 { look.color } else { [0.0; 3] }),
            number("EmissiveFactor", look.glow),
            color("TransparentColor", if clear > 0.0 { [1.0; 3] } else { [0.0; 3] }),
            number("TransparencyFactor", clear),
            number("Opacity", look.opacity),
            color("SpecularColor", [1.0; 3]),
            number("SpecularFactor", 0.25),
            number("Shininess", shine),
            number("ShininessExponent", shine),
            color("ReflectionColor", [1.0; 3]),
            number("ReflectionFactor", look.metallic),
        ];
        self.add(|id| {
            Node::object("Material", id, &name, "Material", "")
                .with([Node::of("Version", 102), Node::of("ShadingModel", "phong"), Node::of("MultiLayer", 0)])
                .settings(settings)
        })
    }

    /// The picture is a part of the file. Every file of a model calls it the same.
    fn texture(&mut self, cover: &Cover, index: u16, swatch: &Swatch) -> Result<i64, String> {
        let key = picture::key(cover, index);
        if let Some(&id) = self.textures.get(&key) {
            return Ok(id);
        }
        let known = self.pictures.saved.get(&key).cloned();
        let Saved { name, png } = match known {
            Some(known) => known,
            None => {
                let name = self.unique(&self.pictures.name(cover));
                let saved = Saved { name, png: picture::png(cover, swatch)?.into_owned() };
                self.pictures.saved.insert(key, saved.clone());
                saved
            }
        };
        // Programs look for the picture under this name next to the model, or save it there.
        let file = format!("{name}.png");
        let names = || [Node::of("RelativeFilename", file.as_str())];
        let texture = self.add(|id| {
            Node::object("Texture", id, &name, "Texture", "")
                .with([
                    Node::of("Type", "TextureVideoClip"),
                    Node::of("Version", 202),
                    Node::of("TextureName", format!("{name}\0\x01Texture")),
                    Node::of("Media", format!("{name}\0\x01Video")),
                    Node::of("FileName", file.as_str()),
                ])
                .with(names())
                .settings([
                    text("UVSet", UV_NAME),
                    choice("WrapModeU", 0),
                    choice("WrapModeV", 0),
                    flag("UseMaterial", true),
                ])
        });
        let video = self.add(|id| {
            Node::object("Video", id, &name, "Video", "Clip")
                .with([Node::of("Type", "Clip")])
                .settings([text("Path", &file)])
                .with([Node::of("UseMipMap", 0), Node::of("Filename", file.as_str())])
                .with(names())
                .with([Node::of("Content", png)])
        });
        self.link(video, texture);
        self.textures.insert(key, texture);
        Ok(texture)
    }
}
