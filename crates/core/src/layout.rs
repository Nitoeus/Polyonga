//! Layouts that come with models from other programs.

use crate::document::Document;
use crate::image::Image;
use crate::object::ObjectId;
use crate::painted::{Painted, spread};
use crate::texture::{ImageId, Pattern, Picture, Texture, Unwrap};
use glam::Vec2;
use polyonga_geometry::{Shape, Uvs};
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

impl Document {
    /// Lays a plain mesh flat as another program did, with a place for every corner of every
    /// face. Without a picture, the layout waits for one.
    pub fn set_layout(&mut self, id: ObjectId, corners: Vec<Vec2>, picture: Option<ImageId>) -> Result {
        let object = self.require(id)?.clone();
        let Some(Shape::Mesh(mesh)) = &object.shape else { return Err("only a mesh can have a given layout".into()) };
        let uvs = Uvs::given(mesh, corners).ok_or("the layout does not fit to the mesh")?;
        let unwrap = Unwrap::default();
        // A single clear pixel stands for the missing picture.
        let shown = picture.unwrap_or_else(|| self.add_image("empty", Image::new(1, 1)));
        let mut painted = Painted::new(shown, unwrap, mesh, &uvs);
        painted.is_given = true;
        let object = self.get_mut(id)?;
        object.unwrap = Some(unwrap);
        object.painted = Some(Arc::new(painted));
        object.texture = picture.map(|p| Texture::new(Pattern::Image(p)));
        Ok(())
    }

    /// Picture that was painted on an object or came with it.
    pub fn own_picture(&self, id: ObjectId) -> Option<ImageId> {
        let picture = self.get(id)?.painted.as_ref()?.picture;
        self.image(picture).filter(|p| p.image.size() != [1, 1]).map(|p| p.id)
    }

    /// Lets the picture move to a layout of our own, where every place has its own pixels.
    pub(crate) fn lay_out_again(&mut self, id: ObjectId) -> Result {
        let object = self.require(id)?.clone();
        let Some(painted) = &object.painted else { return Ok(()) };
        let shown = object.texture.filter(|t| t.pattern == Pattern::Image(painted.picture));
        let mut picture = painted.picture;
        if let Some((texture, old)) = shown.zip(self.image(picture).cloned()) {
            // Places that shared pixels before need more of them now.
            let image = spread(&old.image, texture.repeat);
            picture = self.insert_image(Picture::new(old.id, &old.name, image));
        }
        let mut painted = painted.with_picture(picture);
        // No object can be laid flat like this, so the layout counts as an old one.
        painted.unwrap.angle = 0.0;
        painted.is_given = false;
        let object = self.get_mut(id)?;
        object.painted = Some(Arc::new(painted));
        if shown.is_some() {
            object.texture = Some(Texture::new(Pattern::Image(picture)));
        }
        Ok(())
    }
}
