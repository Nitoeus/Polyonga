//! Materials as palette colors, and their pictures.

use super::file::{File, Result, damaged};
use super::format::{Material, TextureUse};
use super::names::short;
use super::notes::{self, Notes};
use crate::obj_import::closest;
use glam::{Affine2, Vec2};
use polyonga_core::image::Image;
use polyonga_core::palette::Rgb;
use polyonga_core::{Document, ImageId, Swatch};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// Pixels of all pictures together, so that a small file cannot fill the memory.
const MAX_PIXELS: usize = 12 * 4096 * 4096;

/// How a material looks here.
#[derive(Clone)]
pub struct Look {
    pub swatch: u16,
    pub picture: Option<ImageId>,
    /// Number of the layout that the picture needs.
    pub layout: usize,
    /// Moves the picture on the layout.
    pub warp: Affine2,
    /// Nobody can see it, like our collision shapes.
    pub is_hidden: bool,
}

/// Factors for red, green and blue as bits, and whether the picture is solid.
type Tint = ([u32; 3], bool);

#[derive(Default)]
pub struct Materials {
    looks: HashMap<usize, Look>,
    files: HashMap<usize, Option<Image>>,
    pictures: HashMap<(usize, Tint), Option<ImageId>>,
    pixels: usize,
}

impl Materials {
    pub fn look(&mut self, file: &File, doc: &mut Document, notes: &mut Notes, index: Option<usize>) -> Result<Look> {
        let Some(index) = index else {
            return Ok(Look { swatch: 0, picture: None, layout: 0, warp: Affine2::IDENTITY, is_hidden: false });
        };
        if let Some(known) = self.looks.get(&index) {
            return Ok(known.clone());
        }
        let material = file.parts.materials.get(index).ok_or_else(|| damaged("a material is missing"))?;
        let surface = &material.pbr_metallic_roughness;
        let has_maps = [&material.normal_texture, &material.occlusion_texture, &surface.metallic_roughness_texture];
        let glow = material.emissive_texture.as_ref().map(|t| t.index);
        let is_other = glow.is_some() && glow != surface.base_color_texture.as_ref().map(|t| t.index);
        notes.add_if(is_other || has_maps.iter().any(|m| m.is_some()), notes::MAPS);

        let [r, g, b, alpha] = surface.base_color_factor.unwrap_or([1.0; 4]);
        let is_solid = !["BLEND", "MASK"].contains(&material.alpha_mode.as_str());
        let cutoff = if material.alpha_mode == "MASK" { material.alpha_cutoff.unwrap_or(0.5) } else { 1e-3 };
        let is_hidden = !is_solid && alpha < cutoff;
        let picture = match &surface.base_color_texture {
            Some(texture) if !is_hidden => self.picture(file, doc, notes, texture, ([r, g, b], is_solid))?,
            _ => None,
        };
        let swatch = if is_hidden { 0 } else { adopt(doc, notes, swatch(material, picture.is_some())) };
        let texture = surface.base_color_texture.clone().unwrap_or_default();
        let (layout, warp) = warp(&texture);
        let look = Look { swatch, picture, layout, warp, is_hidden };
        self.looks.insert(index, look.clone());
        Ok(look)
    }

    fn picture(
        &mut self,
        file: &File,
        doc: &mut Document,
        notes: &mut Notes,
        texture: &TextureUse,
        (factor, is_solid): ([f32; 3], bool),
    ) -> Result<Option<ImageId>> {
        let part = file.parts.textures.get(texture.index).ok_or_else(|| damaged("a picture is missing"))?;
        let Some(source) = part.source else {
            notes.add(notes::PICTURES);
            return Ok(None);
        };
        let key = (source, (factor.map(f32::to_bits), is_solid));
        if let Some(&known) = self.pictures.get(&key) {
            return Ok(known);
        }
        if let Entry::Vacant(entry) = self.files.entry(source) {
            let is_full = self.pixels > MAX_PIXELS;
            notes.add_if(is_full, notes::PICTURES);
            entry.insert(if is_full { None } else { load(file, notes, source)? });
        }
        let mut out = None;
        if let Some(image) = self.files.get(&source).and_then(Option::as_ref) {
            self.pixels += image.pixels().len();
            if self.pixels > MAX_PIXELS {
                notes.add(notes::PICTURES);
                self.files.insert(source, None);
            } else {
                let mut image = image.clone();
                tint(&mut image, factor, is_solid);
                notes.add_if(!image.is_opaque(), notes::HOLES);
                let name = short(&file.parts.images[source].name);
                out = Some(doc.add_image(if name.is_empty() { "picture" } else { name }, image));
            }
        }
        self.pictures.insert(key, out);
        Ok(out)
    }
}

/// `None` for pictures of a kind that cannot be read.
fn load(file: &File, notes: &mut Notes, source: usize) -> Result<Option<Image>> {
    let part = file.parts.images.get(source).ok_or_else(|| damaged("a picture is missing"))?;
    let Some(view) = part.buffer_view else {
        notes.add(notes::PICTURES);
        return Ok(None);
    };
    let (bytes, _) = file.view(view)?;
    Ok(match Image::decode(bytes) {
        Ok(image) if !image.pixels().is_empty() => Some(image),
        Ok(_) => None,
        Err(e) => {
            polyonga_core::log::write(format!("picture '{}': {e}", part.name));
            notes.add(notes::PICTURES);
            None
        }
    })
}

/// Mixes the color of the material into its picture.
fn tint(image: &mut Image, factor: [f32; 3], is_solid: bool) {
    for (c, factor) in factor.into_iter().enumerate().filter(|(_, f)| *f != 1.0) {
        let table: Vec<u8> = (0..=255).map(|n| Rgb::from_linear([Rgb([n; 3]).linear()[0] * factor; 3]).0[0]).collect();
        for pixel in image.rgba.as_chunks_mut::<4>().0 {
            pixel[c] = table[usize::from(pixel[c])];
        }
    }
    if is_solid {
        image.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    }
}

fn swatch(material: &Material, has_picture: bool) -> Swatch {
    let surface = &material.pbr_metallic_roughness;
    let [r, g, b, alpha] = surface.base_color_factor.unwrap_or([1.0; 4]);
    let mut color = if has_picture { [1.0; 3] } else { [r, g, b] };
    let strength = &material.extensions["KHR_materials_emissive_strength"]["emissiveStrength"];
    let strength = strength.as_f64().unwrap_or(1.0) as f32;
    let brightest = |c: [f32; 3]| c.into_iter().fold(0.0, f32::max);
    let mut glow = brightest(material.emissive_factor) * strength;
    if glow > 0.0 {
        if brightest(color) < 0.05 {
            // Dark surfaces with a light of their own have the color of the light.
            color = material.emissive_factor;
        }
        glow /= brightest(color).max(1e-3);
    }
    let name = short(&material.name);
    let mut out = Swatch::new(if name.is_empty() { "material" } else { name }, Rgb::from_linear(color));
    // The number of a picture for metal says nothing about most of the surface.
    let has_map = surface.metallic_roughness_texture.is_some();
    out.metallic = if has_map { 0.0 } else { surface.metallic_factor.unwrap_or(1.0) };
    out.roughness = surface.roughness_factor.unwrap_or(1.0);
    out.emissive = glow;
    out.opacity = if material.alpha_mode == "BLEND" { alpha } else { 1.0 };
    out.limit();
    out
}

/// Index of a color with the same look, whatever its name is.
fn adopt(doc: &mut Document, notes: &mut Notes, swatch: Swatch) -> u16 {
    let palette = &mut doc.palette;
    let is_same = |s: &Swatch| Swatch { name: s.name.clone(), ..swatch.clone() } == *s;
    // Two equal colors can still be different materials for the user.
    let known = palette.swatches.iter().position(|s| *s == swatch);
    if let Some(i) = known.or_else(|| palette.swatches.iter().position(is_same)) {
        return i as u16;
    }
    palette.push(swatch.clone()).unwrap_or_else(|_| {
        notes.add(notes::COLORS);
        closest(palette, &swatch)
    })
}

/// Number of the layout and how the picture lies on it.
fn warp(texture: &TextureUse) -> (usize, Affine2) {
    let change = &texture.extensions["KHR_texture_transform"];
    let pair = |key: &str, usual: Vec2| {
        let number = |i: usize| change[key][i].as_f64().map(|n| n as f32).filter(|n| n.is_finite());
        number(0).zip(number(1)).map_or(usual, |(x, y)| Vec2::new(x, y))
    };
    let turn = change["rotation"].as_f64().unwrap_or(0.0) as f32;
    let layout = change["texCoord"].as_u64().map_or(texture.tex_coord, |n| n as usize);
    // The file turns the other way, because its pictures begin at the top.
    (layout, Affine2::from_scale_angle_translation(pair("scale", Vec2::ONE), -turn, pair("offset", Vec2::ZERO)))
}
