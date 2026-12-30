//! Pictures that are painted on the model. The surface they were painted on is remembered,
//! so that the paint stays in its place when the shape changes.

use crate::document::Document;
use crate::eval::{Evaluated, Evaluator};
use crate::image::Image;
use crate::object::{Object, ObjectId};
use crate::pack::{Packer, Unpacker, plain};
use crate::texture::{Cover, ImageId, PAGE, Pattern, Picture, Texture, Unwrap};
use glam::{Vec2, Vec3};
use polyonga_geometry::paint::{Canvas, Painter, Pixel, carry};
use polyonga_geometry::{Mesh, Uvs};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

/// Longest side that a picture grows to when it is prepared for painting.
const LARGEST: f32 = 2048.0;

/// The surface that a picture was painted on.
#[derive(Debug, Serialize, Deserialize)]
pub struct Painted {
    pub picture: ImageId,
    /// How the surface was laid flat.
    pub(crate) unwrap: Unwrap,
    /// The layout comes from another program, so it also stays for other pictures.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) is_given: bool,
    #[serde(with = "packed")]
    surface: Surface,
}

#[derive(Debug, PartialEq)]
struct Surface {
    mesh: Mesh,
    corners: Vec<Vec2>,
    piece_of: Vec<u32>,
}

impl PartialEq for Painted {
    fn eq(&self, other: &Self) -> bool {
        // Most copies share the same memory.
        std::ptr::eq(self, other)
            || (self.picture, self.unwrap, self.is_given) == (other.picture, other.unwrap, other.is_given)
                && self.surface == other.surface
    }
}

impl Painted {
    pub(crate) fn new(picture: ImageId, unwrap: Unwrap, mesh: &Mesh, uvs: &Uvs) -> Self {
        let surface = Surface { mesh: plain(mesh), corners: uvs.corners().to_vec(), piece_of: uvs.piece_of.clone() };
        Self { picture, unwrap, is_given: false, surface }
    }

    /// The same places on the picture for a mesh with the same faces, wherever its points
    /// are now. `None` when it has other faces.
    pub(crate) fn uvs(&self, mesh: &Mesh, unit: Vec3, page: Vec2) -> Option<Uvs> {
        let Surface { mesh: old, corners, piece_of } = &self.surface;
        old.has_same_faces(mesh).then(|| Uvs::restore(mesh, unit, page, corners.clone(), piece_of.clone())).flatten()
    }

    /// Copy for a project where the picture has another number.
    pub(crate) fn with_picture(&self, picture: ImageId) -> Self {
        let Surface { mesh, corners, piece_of } = &self.surface;
        let surface = Surface { mesh: mesh.clone(), corners: corners.clone(), piece_of: piece_of.clone() };
        Self { picture, surface, ..*self }
    }

    /// The picture as it has to be for another surface.
    fn carry(&self, picture: &Picture, mesh: &Evaluated, unit: Vec3) -> Option<Picture> {
        let Surface { mesh: old, corners, piece_of } = &self.surface;
        let size = picture.image.size();
        let page = Vec2::new(size[0] as f32, size[1] as f32);
        let old_uvs = Uvs::restore(old, unit, page, corners.clone(), piece_of.clone())?;
        let old = Canvas::new(old, &old_uvs, unit, size);
        let new = Canvas::new(&mesh.mesh, mesh.uvs.as_ref()?, unit, size);
        let image = Image::from_pixels(size, &carry(&old, picture.image.pixels(), &new));
        Some(Picture::new(picture.id, &picture.name, image))
    }
}

mod packed {
    use super::*;
    use serde::de::Error;

    pub fn serialize<S: serde::Serializer>(surface: &Surface, out: S) -> std::result::Result<S::Ok, S::Error> {
        let mut pack = Packer::default();
        pack.add_mesh(&surface.mesh);
        surface.corners.iter().flat_map(|c| c.to_array()).for_each(|n| pack.add_float(n));
        surface.piece_of.iter().for_each(|&p| pack.add(p));
        pack.write(out)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> std::result::Result<Surface, D::Error> {
        read(Unpacker::read(from)?).ok_or_else(|| D::Error::custom("a painted surface is not complete"))
    }

    fn read(mut pack: Unpacker) -> Option<Surface> {
        let mesh = pack.mesh()?;
        let faces = mesh.faces.len();
        let count = mesh.faces.iter().map(|f| f.verts.len()).sum();
        let corners = pack.list(count, |s| Some(Vec2::new(s.float()?, s.float()?)))?;
        let piece_of = pack.list(faces, Unpacker::next)?;
        let is_fine = corners.iter().all(|c| c.is_finite()) && piece_of.iter().all(|&p| (p as usize) < faces);
        is_fine.then_some(Surface { mesh, corners, piece_of })
    }
}
/// Paint that was moved to a changed surface.
pub(crate) struct Carried {
    mesh: Arc<Evaluated>,
    from: Arc<Picture>,
    picture: Arc<Picture>,
}

impl Evaluator {
    /// What covers the colors of an object. Paint is moved to where it belongs when the
    /// shape got other faces.
    pub fn cover(&mut self, doc: &Document, object: &Object) -> Option<Cover> {
        let cover = doc.plain_cover(object)?;
        let Some(painted) = object.painted.as_ref().filter(|p| p.picture == cover.picture.id) else {
            return Some(cover);
        };
        let mesh = self.object(doc, object.id);
        if mesh.keeps_paint || mesh.uvs.is_none() {
            return Some(cover);
        }
        let known = self.carried.get(&object.id);
        let known = known.filter(|c| Arc::ptr_eq(&c.mesh, &mesh) && Arc::ptr_eq(&c.from, &cover.picture));
        let picture = match known {
            Some(known) => known.picture.clone(),
            None => {
                let picture = Arc::new(painted.carry(&cover.picture, &mesh, doc.unit_lengths(object.id))?);
                let carried = Carried { mesh, from: cover.picture, picture: picture.clone() };
                self.carried.insert(object.id, carried);
                picture
            }
        };
        Some(Cover { picture, is_carried: true, ..cover })
    }
}

impl Document {
    /// Gives an object a picture of its own that can be painted, unless it has one already.
    /// Whatever covers it now stays visible in the new picture.
    pub fn begin_paint(&mut self, id: ObjectId, plan: Unwrap, evaluator: &mut Evaluator) -> Result {
        if self.require(id)?.unwrap.is_none() {
            self.unwrap_object(id, plan)?;
        }
        let object = self.get_mut(id)?;
        if object.texture.is_some_and(|t| t.pattern == Pattern::Checker) {
            // The squares are only a test; what was painted before comes back.
            object.texture = object.painted.as_ref().map(|p| Texture::new(Pattern::Image(p.picture)));
        }
        if evaluator.object(self, id).uvs.as_ref().is_some_and(Uvs::leaves_page) {
            self.lay_out_again(id)?;
        }
        let object = self.require(id)?.clone();
        let mesh = evaluator.object(self, id);
        let uvs = mesh.uvs.as_ref().filter(|_| !mesh.mesh.faces.is_empty()).ok_or("the object has no surface")?;
        let cover = evaluator.cover(self, &object);
        let is_ready = |c: &Cover| {
            let is_painted = object.painted.as_ref().is_some_and(|p| p.picture == c.picture.id);
            is_painted && mesh.keeps_paint && c.repeat == 1.0 && self.users(c.picture.id) == 1
        };
        if cover.as_ref().is_some_and(is_ready) {
            return Ok(());
        }
        let (name, image) = match &cover {
            Some(cover) => (cover.picture.name.as_str(), spread(&cover.picture.image, cover.repeat)),
            None => ("paint", Image::new(PAGE, PAGE)),
        };
        let picture = self.insert_image(Picture::new(ImageId(0), name, image));
        let mut painted = Painted::new(picture, object.unwrap.unwrap_or_default(), &mesh.mesh, uvs);
        painted.is_given = mesh.keeps_paint && object.painted.as_ref().is_some_and(|p| p.is_given);
        let object = self.get_mut(id)?;
        object.painted = Some(Arc::new(painted));
        object.texture = Some(Texture::new(Pattern::Image(picture)));
        Ok(())
    }

    /// Paints the picture that [`Self::begin_paint`] prepared.
    pub fn painter(&self, id: ObjectId, mesh: &Evaluated) -> Result<Painter> {
        const MISSING: &str = "the object has no picture to paint on";
        let object = self.require(id)?;
        let picture = object.painted.as_ref().and_then(|p| self.image(p.picture)).ok_or(MISSING)?;
        let uvs = mesh.uvs.as_ref().filter(|_| mesh.keeps_paint).ok_or(MISSING)?;
        let pixels = picture.image.pixels().to_vec();
        Ok(Painter::new(&mesh.mesh, uvs, self.unit_lengths(id), picture.image.size(), pixels))
    }

    /// Stores what was painted. Objects that share the picture keep the old one.
    pub fn set_paint(&mut self, id: ObjectId, pixels: &[Pixel]) -> Result {
        let painted = self.require(id)?.painted.clone().ok_or("the object has no picture to paint on")?;
        let old = self.image(painted.picture).ok_or("a picture is missing")?;
        if old.image.pixels().len() != pixels.len() {
            return Err("the picture has another size".into());
        }
        let picture = Picture::new(old.id, &old.name, Image::from_pixels(old.image.size(), pixels));
        if self.users(painted.picture) > 1 {
            let new = self.insert_image(picture);
            let object = self.get_mut(id)?;
            object.painted = Some(Arc::new(painted.with_picture(new)));
            object.texture = Some(Texture::new(Pattern::Image(new)));
        } else if let Some(place) = self.images.iter_mut().find(|p| p.id == painted.picture) {
            *place = Arc::new(picture);
        }
        Ok(())
    }
}

/// The picture with its repetitions, and large enough for fine strokes.
pub(crate) fn spread(image: &Image, repeat: f32) -> Image {
    let longest = image.width.max(image.height) as f32;
    let scale = repeat.ceil().max(PAGE as f32 / longest).min((LARGEST / longest).max(1.0));
    if scale <= 1.0 && repeat == 1.0 {
        return image.clone();
    }
    let size = image.size().map(|s| ((s as f32 * scale).round() as usize).max(1));
    let from = image.size();
    let color = |x: usize, y: usize| {
        let at = |i: usize, axis: usize| {
            let at = (i as f32 + 0.5) / size[axis] as f32 * repeat;
            (at.fract() * from[axis] as f32) as usize % from[axis]
        };
        image.pixels()[at(y, 1) * from[0] + at(x, 0)]
    };
    let pixels: Vec<Pixel> = (0..size[0] * size[1]).map(|i| color(i % size[0], i / size[0])).collect();
    Image::from_pixels(size, &pixels)
}
