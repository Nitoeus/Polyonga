//! Pictures on the surface of objects.

use crate::document::Document;
use crate::image::Image;
use crate::object::{Object, ObjectId};
use crate::painted::Painted;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, LazyLock, OnceLock};

/// Pixels along each side of the picture that the space between pieces refers to, for
/// objects without a picture of their own.
pub(crate) const PAGE: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ImageId(pub u32);

/// A picture that belongs to the project.
#[derive(Debug, Serialize, Deserialize)]
pub struct Picture {
    pub id: ImageId,
    pub name: String,
    /// Stored next to the text of the project.
    #[serde(skip)]
    pub image: Image,
    #[serde(skip)]
    png: OnceLock<Vec<u8>>,
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        (self.id, &self.name) == (other.id, &other.name) && self.image == other.image
    }
}

impl Picture {
    pub fn new(id: ImageId, name: impl Into<String>, image: Image) -> Self {
        Self { id, name: name.into(), image, png: OnceLock::new() }
    }

    /// The picture as a PNG file, which is made only once.
    pub fn png(&self) -> Result<&[u8], String> {
        if self.png.get().is_none() {
            // Another thread can be faster, with the same result.
            let _ = self.png.set(self.image.to_png()?);
        }
        Ok(self.png.get().map_or(&[], Vec::as_slice))
    }

    fn load(&self, png: &[u8]) -> Result<Self, String> {
        Ok(Self { png: OnceLock::from(png.to_vec()), ..Self::new(self.id, &self.name, Image::from_png(png)?) })
    }
}

/// How the surface of an object is laid flat.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unwrap {
    /// Faces that meet at a larger angle in degrees are cut apart.
    pub angle: f32,
    /// Pixels between the pieces.
    pub gap: f32,
}

impl Default for Unwrap {
    fn default() -> Self {
        Self { angle: 66.0, gap: 4.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    /// Squares that show how the surface was laid flat.
    Checker,
    Image(ImageId),
}

/// Covers the colors of an object, except where the picture is see-through.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Texture {
    pub pattern: Pattern,
    /// How often the picture repeats in each direction.
    pub repeat: f32,
}

impl Texture {
    pub fn new(pattern: Pattern) -> Self {
        Self { pattern, repeat: 1.0 }
    }
}

/// A texture with its picture, ready to be drawn.
#[derive(Clone, Debug)]
pub struct Cover {
    pub picture: Arc<Picture>,
    pub repeat: f32,
    /// Set when the picture was painted before the shape got other faces.
    pub is_carried: bool,
}

impl PartialEq for Cover {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.picture, &other.picture) && self.repeat == other.repeat
    }
}

static CHECKER: LazyLock<Arc<Picture>> = LazyLock::new(|| {
    const SIDE: u32 = 512;
    const SQUARE: u32 = 32;
    let mut image = Image::new(SIDE, SIDE);
    for (i, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as u32 % SIDE / SQUARE, i as u32 / SIDE / SQUARE);
        let gray = if (x + y) % 2 == 0 { 226 } else { 128 };
        *pixel = [gray, gray, gray, 255];
    }
    Arc::new(Picture::new(ImageId(u32::MAX), "checker", image))
});

impl Document {
    pub fn images(&self) -> &[Arc<Picture>] {
        &self.images
    }

    pub fn image(&self, id: ImageId) -> Option<&Arc<Picture>> {
        self.images.iter().find(|p| p.id == id)
    }

    /// Adds a picture, or finds the same one when the project already has it.
    pub fn add_image(&mut self, name: &str, image: Image) -> ImageId {
        if let Some(known) = self.images.iter().find(|p| p.image == image) {
            return known.id;
        }
        self.insert_image(Picture::new(ImageId(0), name, image))
    }

    pub(crate) fn insert_image(&mut self, mut picture: Picture) -> ImageId {
        picture.id = ImageId(self.images.iter().map(|p| p.id.0 + 1).max().unwrap_or(1));
        let id = picture.id;
        self.images.push(Arc::new(picture));
        id
    }

    /// Lays an object flat, or changes how that is done.
    pub fn unwrap_object(&mut self, id: ObjectId, unwrap: Unwrap) -> Result<(), String> {
        let object = self.get_mut(id)?;
        if object.is_group() {
            return Err("a group has no mesh; pick one of its shapes".into());
        }
        object.unwrap = Some(unwrap);
        Ok(())
    }

    /// Puts a texture on an object, which is laid flat for it when necessary.
    pub fn set_texture(&mut self, id: ObjectId, texture: Option<Texture>) -> Result<(), String> {
        if let Some(Texture { pattern: Pattern::Image(image), .. }) = texture
            && self.image(image).is_none()
        {
            return Err(format!("picture {} does not exist", image.0));
        }
        if texture.is_some() {
            let unwrap = self.require(id)?.unwrap.unwrap_or_default();
            self.unwrap_object(id, unwrap)?;
        }
        let object = self.get_mut(id)?;
        object.texture = texture;
        // The test squares only cover the paint for a while.
        let is_kept = |p: &Arc<Painted>| {
            texture.is_some_and(|t| t.pattern == Pattern::Checker || t.pattern == Pattern::Image(p.picture))
        };
        let given = object.painted.take_if(|p| !is_kept(p)).filter(|p| p.is_given);
        object.painted = object.painted.take().or_else(|| {
            let given = given?;
            Some(match texture.map(|t| t.pattern) {
                Some(Pattern::Image(new)) => Arc::new(given.with_picture(new)),
                _ => given,
            })
        });
        Ok(())
    }

    /// Forgets how an object is laid flat, and the picture that needs it.
    pub fn remove_unwrap(&mut self, id: ObjectId) -> Result<(), String> {
        let object = self.get_mut(id)?;
        (object.unwrap, object.texture, object.painted) = (None, None, None);
        Ok(())
    }

    /// What covers the colors of an object, without a look at its shape.
    pub(crate) fn plain_cover(&self, object: &Object) -> Option<Cover> {
        let texture = object.texture.filter(|_| object.unwrap.is_some())?;
        let picture = match texture.pattern {
            Pattern::Checker => CHECKER.clone(),
            Pattern::Image(id) => self.image(id)?.clone(),
        };
        Some(Cover { picture, repeat: texture.repeat, is_carried: false })
    }

    /// Size in pixels of the picture that an object is laid out for.
    pub(crate) fn page(&self, object: &Object) -> [u32; 2] {
        let shown = match object.texture.map(|t| t.pattern) {
            Some(Pattern::Image(id)) => Some(id),
            _ => object.painted.as_ref().map(|p| p.picture),
        };
        // A single pixel only stands for a missing picture.
        let shown = shown.and_then(|id| self.image(id)).filter(|p| p.image.size() != [1, 1]);
        shown.map_or([PAGE; 2], |p| [p.image.width, p.image.height])
    }

    /// Number of objects and views that need a picture.
    pub(crate) fn users(&self, id: ImageId) -> usize {
        let shows = |o: &Object| o.texture.is_some_and(|t| t.pattern == Pattern::Image(id));
        let objects = self.objects.iter().filter(|o| shows(o) || o.painted.as_ref().is_some_and(|p| p.picture == id));
        objects.count() + self.references.iter().filter(|r| r.picture == id).count()
    }

    /// Pictures stay for undo after an object gives them up, but files do not need them.
    pub(crate) fn without_unused_images(&self) -> Self {
        let mut out = self.clone();
        out.images.retain(|p| self.users(p.id) > 0);
        out
    }

    /// Fills in the pixels after the text of a project was read.
    pub(crate) fn load_images<B: AsRef<[u8]>>(&mut self, files: &[B]) -> Result<(), String> {
        if files.len() != self.images.len() {
            return Err("the project is damaged: a picture is missing".into());
        }
        for (picture, file) in self.images.iter_mut().zip(files) {
            *picture = Arc::new(picture.load(file.as_ref())?);
        }
        Ok(())
    }

    /// Takes over the texture that an object has in another project.
    pub(crate) fn adopt_texture(&mut self, object: &mut Object, other: &Document) {
        let mut adopt = |id: ImageId| other.image(id).map(|p| self.add_image(&p.name, p.image.clone()));
        if let Some(painted) = &object.painted {
            object.painted = adopt(painted.picture).map(|id| Arc::new(painted.with_picture(id)));
        }
        if let Some(Texture { pattern: Pattern::Image(id), .. }) = &mut object.texture {
            match adopt(*id) {
                Some(new) => *id = new,
                None => object.texture = None,
            }
        }
    }

    /// Repairs values after loading a file.
    pub(crate) fn validate_textures(&mut self) -> Result<(), String> {
        for (i, picture) in self.images.iter().enumerate() {
            if self.images[..i].iter().any(|p| p.id == picture.id) || picture.id.0 >= u32::MAX - 1 {
                return Err(format!("the project is damaged: picture {} is not unique", picture.id.0));
            }
        }
        let known: Vec<ImageId> = self.images.iter().map(|p| p.id).collect();
        for object in &mut self.objects {
            let mut fixed = (object.unwrap, object.texture);
            if let Some(unwrap) = &mut fixed.0 {
                *unwrap = Unwrap { angle: unwrap.angle.clamp(1.0, 85.0), gap: unwrap.gap.clamp(0.0, 64.0) };
            }
            if matches!(fixed.1, Some(Texture { pattern: Pattern::Image(id), .. }) if !known.contains(&id)) {
                fixed.1 = None;
            }
            if let Some(texture) = &mut fixed.1 {
                texture.repeat = texture.repeat.clamp(0.01, 1000.0);
                fixed.0.get_or_insert_default();
            }
            if fixed != (object.unwrap, object.texture) {
                let object = Arc::make_mut(object);
                (object.unwrap, object.texture) = fixed;
            }
            let is_lost = |p: &Arc<Painted>| !known.contains(&p.picture) || object.unwrap.is_none();
            if object.painted.as_ref().is_some_and(is_lost) {
                Arc::make_mut(object).painted = None;
            }
        }
        Ok(())
    }
}
