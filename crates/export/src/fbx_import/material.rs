//! Materials and the pictures on them. FBX has no roughness and no metal, but some programs
//! agree on the settings that stand for them.

use super::scene::{Object, ROOT};
use super::{Reader, Result};
use crate::glb_import::format::{Gltf, ImagePart, Material, Surface, TexturePart, TextureUse};
use crate::glb_import::notes;
use glam::DVec3;
use polyonga_core::palette::Rgb;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

/// Folders above the model whose pictures are searched.
const FOLDERS: usize = 3;
/// Larger pictures could not be used anyway.
const MOST_BYTES: u64 = 256 * 1024 * 1024;

/// What was read before, by the numbers in the file.
#[derive(Default)]
pub struct Materials<'a> {
    /// Number of the material with the name of the layout for its picture.
    looks: HashMap<i64, (usize, &'a str)>,
    textures: HashMap<i64, usize>,
    /// Pictures by the number of what holds them, or by their file.
    images: HashMap<(i64, PathBuf), usize>,
}

/// Names of these for the materials of several programs and renderers.
const COLORS: [&str; 14] = [
    "diffusecolor",
    "diffuse",
    "diffusetexture",
    "diff_map",
    "diffuse_map",
    "diffusemap",
    "texmap_diffuse",
    "texmapdiffuse",
    "basecolor",
    "base_color",
    "base_color_map",
    "basecolormap",
    "basecolor_map",
    "tex_color_map",
];

/// Settings that programs tie the picture with the colors to.
fn is_color(setting: &str) -> bool {
    let name = setting.rsplit('|').next().unwrap_or_default().to_lowercase();
    COLORS.contains(&name.as_str())
}

impl<'a> Reader<'a> {
    /// Number of a material, and the name of the layout that its picture needs.
    pub(super) fn material(&mut self, object: Object<'a>) -> Result<(usize, &'a str)> {
        if let Some(&known) = self.materials.looks.get(&object.id) {
            return Ok(known);
        }
        let scene = self.scene;
        // These two write colors and the settings for metal and roughness in the same way.
        let is_known = scene.is_blender || scene.is_polyonga;
        let color = |setting: &str| {
            let DVec3 { x, y, z } = object.vector(setting)?;
            let color = [x, y, z].map(|c| c.clamp(0.0, 1.0) as f32);
            Some(if is_known { color } else { Rgb(color.map(|c| (c * 255.0).round() as u8)).linear() })
        };
        let part = |setting: &str| object.number(setting).map(|n| n.max(0.0) as f32);

        let mut pictures = scene.links_below(object.id).iter().filter_map(|l| {
            let below = scene.objects.get(&l.id)?;
            // Of several pictures on each other only the first one is read.
            let layered = (below.kind == "LayeredTexture").then(|| scene.below(below.id, "Texture").next());
            let texture = layered.unwrap_or(Some(*below)).filter(|t| t.kind == "Texture")?;
            Some((l.setting, texture))
        });
        let picture = pictures.clone().find(|p| is_color(p.0)).map(|p| p.1);
        let is_same = |texture: &Object| picture.is_some_and(|p| p.id == texture.id);
        let is_clear = pictures.clone().any(|(setting, _)| setting.starts_with("Transparen"));
        let has_maps = pictures.any(|(setting, t)| !is_same(&t) && !setting.starts_with("Transparen"));

        let factor = part("DiffuseFactor").unwrap_or(1.0).min(1.0);
        let base = color("DiffuseColor").unwrap_or([0.8; 3]).map(|c| c * factor);
        let base = if picture.is_some() { [1.0; 3] } else { base };
        let opacity = self.opacity(&object);
        let shine = part("ShininessExponent").or_else(|| part("Shininess"));
        let roughness = shine.map_or(0.85, |s| (1.0 - s.sqrt() / 10.0).clamp(0.0, 1.0));
        let use_of = |index: usize| TextureUse { index, ..TextureUse::default() };
        let texture = picture.map(|p| self.texture(p));
        let out = Material {
            name: object.name().to_owned(),
            pbr_metallic_roughness: Surface {
                base_color_factor: Some([base[0], base[1], base[2], opacity]),
                base_color_texture: texture.map(use_of),
                metallic_factor: Some(if is_known { part("ReflectionFactor").unwrap_or(0.0).min(1.0) } else { 0.0 }),
                roughness_factor: Some(roughness),
                metallic_roughness_texture: None,
            },
            // Only the note about it is made of this.
            normal_texture: has_maps.then(TextureUse::default),
            emissive_factor: color("EmissiveColor").unwrap_or_default(),
            alpha_mode: if opacity < 1.0 || is_clear { "BLEND" } else { "OPAQUE" }.into(),
            extensions: json!({
                "KHR_materials_emissive_strength": { "emissiveStrength": part("EmissiveFactor").unwrap_or(1.0) },
            }),
            ..Material::default()
        };
        self.parts.gltf.materials.push(out);
        let layout = picture.and_then(|p| p.text("UVSet")).unwrap_or_default();
        let look = (self.parts.gltf.materials.len() - 1, layout);
        self.materials.looks.insert(object.id, look);
        Ok(look)
    }

    /// Some programs write materials for water or glass as completely clear. A file where nothing
    /// else can be seen would be empty then.
    pub(super) fn show_hidden(&mut self) {
        let Gltf { meshes, materials, .. } = &mut self.parts.gltf;
        let alpha = |m: &Material| m.pbr_metallic_roughness.base_color_factor.map(|c| c[3]);
        let mut used = meshes.iter().flat_map(|m| &m.primitives).map(|p| p.material);
        if used.all(|m| m.is_some_and(|m| alpha(&materials[m]) == Some(0.0))) {
            for color in materials.iter_mut().filter_map(|m| m.pbr_metallic_roughness.base_color_factor.as_mut()) {
                color[3] = 1.0;
            }
        }
    }

    fn opacity(&self, object: &Object) -> f32 {
        if object.has("Opacity") {
            return object.number("Opacity").unwrap_or(1.0).clamp(0.0, 1.0) as f32;
        }
        let clear = object.vector("TransparentColor").map_or(0.0, |c| c.element_sum() / 3.0);
        let clear = clear * object.number("TransparencyFactor").unwrap_or(0.0);
        // Many programs write solid surfaces as completely clear ones.
        if clear > 0.99 { 1.0 } else { (1.0 - clear).clamp(0.0, 1.0) as f32 }
    }

    fn texture(&mut self, object: Object) -> usize {
        if let Some(&known) = self.materials.textures.get(&object.id) {
            return known;
        }
        let video = self.scene.below(object.id, "Video").next();
        let inside = video.and_then(|v| match v.record.child("Content")?.values.first()? {
            super::record::Value::Bytes(bytes) if !bytes.is_empty() => Some((v.id, bytes)),
            _ => None,
        });
        let records = || [Some(object.record), video.map(|v| v.record)].into_iter().flatten();
        let names = ["RelativeFilename", "FileName", "Filename"];
        let names: Vec<&str> =
            names.iter().flat_map(|n| records().map(|r| r.text_of(n))).filter(|n| !n.is_empty()).collect();
        let path = if inside.is_some() { None } else { self.outside(&names) };
        let key = inside.map(|(id, _)| (id, PathBuf::new())).or_else(|| Some((ROOT, path.clone()?)));
        let known = key.as_ref().and_then(|key| self.materials.images.get(key).copied());
        if let Some(image) = known {
            self.parts.gltf.textures.push(TexturePart { source: Some(image) });
            self.materials.textures.insert(object.id, self.parts.gltf.textures.len() - 1);
            return self.parts.gltf.textures.len() - 1;
        }
        let bytes = inside.map(|(_, bytes)| bytes.clone()).or_else(|| self.load(&path?));
        // A picture without its bytes becomes a note for the user.
        let buffer_view = bytes.map(|b| self.parts.bytes(b));
        let file = names.first().and_then(|n| n.rsplit(['/', '\\']).next()).unwrap_or_default();
        let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
        let name = if name.is_empty() { object.name() } else { name };
        let gltf = &mut self.parts.gltf;
        gltf.images.push(ImagePart { name: name.to_owned(), buffer_view });
        gltf.textures.push(TexturePart { source: Some(gltf.images.len() - 1) });
        if let Some(key) = key {
            self.materials.images.insert(key, gltf.images.len() - 1);
        }
        self.materials.textures.insert(object.id, gltf.textures.len() - 1);
        gltf.textures.len() - 1
    }

    /// Place of a picture near the model. Files from elsewhere name folders of another computer,
    /// so only the folder of the model is searched, and the folders for pictures that games have
    /// next to those of their models.
    fn outside(&self, names: &[&str]) -> Option<PathBuf> {
        let folder = self.folder?;
        let mut places: Vec<PathBuf> = Vec::new();
        for name in names {
            let name = name.replace('\\', "/");
            let path = Path::new(&name);
            let is_near = path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
            if is_near && !name.contains(':') {
                places.push(folder.join(path));
            }
            if let Some(file) = name.rsplit('/').next().filter(|f| !f.is_empty() && !f.contains(':') && *f != "..") {
                let near = ["", "textures", &format!("{}.fbm", self.name)].map(|f| folder.join(f).join(file));
                places.extend(near);
                let own = folder.file_name().unwrap_or_default();
                let shared = folder.ancestors().skip(1).take(FOLDERS).map(|f| f.join("Textures"));
                places.extend(shared.flat_map(|f| [f.join(own).join(file), f.join(file)]));
            }
        }
        places.into_iter().find(|p| p.is_file())
    }

    fn load(&mut self, path: &Path) -> Option<Vec<u8>> {
        let is_small = std::fs::metadata(path).is_ok_and(|m| m.len() <= MOST_BYTES);
        let bytes = if is_small { std::fs::read(path) } else { Err(std::io::ErrorKind::FileTooLarge.into()) };
        bytes
            .inspect_err(|e| {
                polyonga_core::log::write(format!("picture '{}': {e}", path.display()));
                self.notes.add(notes::PICTURES);
            })
            .ok()
    }
}
