//! Turns several objects into one with a single picture.

use crate::document::Document;
use crate::eval::{Evaluated, Evaluator, MAX_FACES, Stance};
use crate::image::Image;
use crate::morph::Shaping;
use crate::object::{Object, ObjectId, Transform};
use crate::painted::Painted;
use crate::palette::{Palette, Swatch};
use crate::texture::{ImageId, Pattern, Picture, Texture, Unwrap};
use glam::{Mat4, Vec2, Vec3};
use polyonga_geometry::bake::{Bake, Look, Progress, Shadow, Sheet};
use polyonga_geometry::{DIRECT_SWATCH, Mesh, Shape, Uvs};
use std::sync::Arc;

type Result<T = ()> = std::result::Result<T, String>;

/// Sizes of the new picture in pixels.
pub const BAKE_SIZES: [u32; 3] = [512, 1024, 2048];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeOptions {
    /// Pixels along each side of the picture.
    pub size: u32,
    /// Without colors, the shadows lie on white.
    pub colors: bool,
    pub shadow: bool,
    /// How dark the shadows are, from 0 to 1.
    pub strength: f32,
    /// How far surfaces throw their shadow, in meters.
    pub distance: f32,
}

impl Default for BakeOptions {
    fn default() -> Self {
        Self { size: 1024, colors: true, shadow: true, strength: 0.6, distance: 0.5 }
    }
}

impl BakeOptions {
    fn check(&self) -> Result {
        if !BAKE_SIZES.contains(&self.size) {
            return Err("the picture can have 512, 1024 or 2048 pixels on each side".into());
        }
        if !self.colors && !self.shadow {
            return Err("bake colors, shadows or both".into());
        }
        if !(0.0..=1.0).contains(&self.strength) || !(self.distance.is_finite() && self.distance > 0.0) {
            return Err("shadows need a strength from 0 to 1 and a distance above zero".into());
        }
        Ok(())
    }
}

/// Everything that is needed for baking, so that it can run without the project.
pub struct BakeJob {
    options: BakeOptions,
    hidden: Vec<ObjectId>,
    place: Vec3,
    mesh: Mesh,
    is_smooth: bool,
    looks: Vec<Look>,
    pictures: Vec<Arc<Picture>>,
    /// Places on the old pictures for all corners.
    corners: Vec<Vec2>,
    /// Shape keys with their values and the ways of the points.
    keys: Vec<(String, f32, Vec<Vec3>)>,
}

/// A finished object that is not part of the project yet.
pub struct BakedObject {
    hidden: Vec<ObjectId>,
    place: Vec3,
    mesh: Mesh,
    is_smooth: bool,
    unwrap: Unwrap,
    uvs: Uvs,
    image: Image,
    keys: Vec<(String, f32, Vec<Vec3>)>,
    /// Pixels along one meter of the surface.
    pub density: f32,
}

/// The first color that reflects light in the same way. The picture holds the colors
/// themselves, so one material is enough for all of them.
fn same_surface(palette: &Palette, swatch: u16) -> u16 {
    let surface = |s: &Swatch| [s.metallic, s.roughness, s.emissive, s.opacity];
    let own = surface(palette.get(swatch));
    palette.swatches.iter().position(|s| surface(s) == own).map_or(swatch, |i| i as u16)
}

impl BakeJob {
    /// Collects the visible shapes among some objects and everything below them.
    pub fn new(doc: &Document, ids: &[ObjectId], options: BakeOptions, evaluator: &mut Evaluator) -> Result<Self> {
        options.check()?;
        let doc = &*doc.at_rest();
        let hidden = doc.top_level(ids);
        let wanted: Vec<_> = hidden.iter().flat_map(|&id| doc.subtree(id)).collect();
        // Shape keys go along with a model at rest. A pose would bend them, too.
        let keeps_keys = |id: ObjectId| {
            let is_posed = doc.rig_of(id).is_some_and(|(_, rig)| rig.is_posed());
            !is_posed && doc.get(id).is_some_and(|o| !o.morphs().is_empty())
        };
        let mut instances = evaluator.scene_of(doc, |_| Stance::Own, keeps_keys);
        instances.retain(|i| wanted.contains(&i.id) && (!i.is_operand || ids.contains(&i.id)));
        let faces: usize = instances.iter().map(|i| i.mesh.mesh.faces.len()).sum();
        if faces == 0 {
            return Err("there is no visible shape to bake".into());
        }
        if faces > MAX_FACES {
            return Err("these are too many faces to bake at once".into());
        }
        let smooth = |id: ObjectId| doc.get(id).map_or(0.0, |o| o.smooth);
        let is_smooth = instances.iter().any(|i| smooth(i.id) > 0.0);
        let mut job = Self {
            options,
            hidden,
            place: Vec3::ZERO,
            mesh: Mesh::default(),
            is_smooth,
            looks: Vec::with_capacity(faces),
            pictures: Vec::new(),
            corners: Vec::new(),
            keys: Vec::new(),
        };
        for instance in &instances {
            let cover = instance.cover.as_ref().filter(|_| options.colors);
            let sheet = cover.map(|c| job.sheet(&c.picture));
            job.add(&doc.palette, &instance.mesh, sheet, cover.map_or(1.0, |c| c.repeat));
            let mut mesh = instance.mesh.mesh.clone();
            for (face, &swatch) in mesh.faces.iter_mut().zip(&instance.mesh.swatches) {
                face.slot = DIRECT_SWATCH | same_surface(&doc.palette, swatch);
            }
            if is_smooth {
                mesh.mark_sharp(smooth(instance.id));
            } else {
                mesh.sharp.clear();
            }
            // Mirrored shapes turn their faces around, and the corners with them.
            let is_mirrored = instance.world.determinant() < 0.0;
            if is_mirrored {
                let mut end = job.corners.len();
                for face in mesh.faces.iter().rev() {
                    job.corners[end - face.verts.len()..end].reverse();
                    end -= face.verts.len();
                }
            }
            mesh.transform(instance.world);
            let first = job.mesh.positions.len();
            job.mesh.append(&mesh);
            if let Some(shaping) = evaluator.shaping(doc, instance.id).filter(|_| keeps_keys(instance.id)) {
                let object = doc.require(instance.id)?;
                job.add_keys(object, &shaping, instance.world, first);
            }
        }
        let count = job.mesh.positions.len();
        job.keys.iter_mut().for_each(|k| k.2.resize(count, Vec3::ZERO));
        let bounds = job.mesh.bounds();
        job.place = bounds.center().with_y(bounds.min.y);
        job.mesh.translate(-job.place);
        Ok(job)
    }

    fn sheet(&mut self, picture: &Arc<Picture>) -> usize {
        self.pictures.iter().position(|p| Arc::ptr_eq(p, picture)).unwrap_or_else(|| {
            self.pictures.push(picture.clone());
            self.pictures.len() - 1
        })
    }

    fn add(&mut self, palette: &Palette, mesh: &Evaluated, sheet: Option<usize>, repeat: f32) {
        let sheet = sheet.filter(|_| mesh.uvs.is_some());
        self.looks.extend(mesh.swatches.iter().map(|&s| {
            let swatch = palette.get(s);
            let color = if self.options.colors { swatch.color.0 } else { [255; 3] };
            Look { color, sheet, glows: swatch.emissive > 0.0, is_clear: !swatch.is_solid() }
        }));
        match &mesh.uvs {
            Some(uvs) => self.corners.extend(uvs.corners().iter().map(|&c| c * repeat)),
            None => {
                let count: usize = mesh.mesh.faces.iter().map(|f| f.verts.len()).sum();
                self.corners.resize(self.corners.len() + count, Vec2::ZERO);
            }
        }
    }

    /// Adds the keys of an object whose points begin at `first`. Those with one name become one,
    /// which can only have one value. Where it was another, the rest makes up for it.
    fn add_keys(&mut self, object: &Object, shaping: &Shaping, world: Mat4, first: usize) {
        for (i, key) in object.morphs().iter().enumerate() {
            let at = self.keys.iter().position(|k| k.0 == key.name).unwrap_or_else(|| {
                self.keys.push((key.name.clone(), key.value, Vec::new()));
                self.keys.len() - 1
            });
            let (_, value, all) = &mut self.keys[at];
            let moves: Vec<Vec3> = shaping.moves(i).iter().map(|&m| world.transform_vector3(m)).collect();
            if key.value != *value {
                let points = self.mesh.positions[first..].iter_mut();
                points.zip(&moves).for_each(|(p, m)| *p += *m * (key.value - *value));
            }
            all.resize(first, Vec3::ZERO);
            all.extend(moves);
        }
    }

    /// Square meters of the surface.
    pub fn area(&self) -> f32 {
        self.mesh.faces.iter().map(|f| self.mesh.area_vector(&f.verts).length()).sum()
    }

    /// Takes some seconds. `None` when it was stopped.
    pub fn run(self, progress: &Progress) -> Option<BakedObject> {
        let BakeOptions { size, strength, distance, .. } = self.options;
        // Small copies of the picture mix neighbors, so a larger one needs more space.
        let unwrap = Unwrap { gap: size as f32 / 256.0, ..Unwrap::default() };
        let uvs = Uvs::unwrap(&self.mesh, Vec3::ONE, unwrap.angle, Vec2::splat(size as f32), unwrap.gap);
        progress.set(0.1)?;
        let sheets: Vec<_> =
            self.pictures.iter().map(|p| Sheet { size: p.image.size(), pixels: p.image.pixels() }).collect();
        let bake = Bake {
            mesh: &self.mesh,
            uvs: &uvs,
            size: [size as usize; 2],
            looks: &self.looks,
            sheets: &sheets,
            corners: &self.corners,
            shadow: self.options.shadow.then_some(Shadow { strength, distance }),
        };
        let baked = bake.run(progress)?;
        let image = Image::from_pixels([size as usize; 2], &baked.pixels);
        let Self { hidden, place, mesh, is_smooth, keys, .. } = self;
        Some(BakedObject { hidden, place, mesh, is_smooth, unwrap, uvs, image, keys, density: baked.density })
    }
}

impl Document {
    /// Adds a baked object and hides those it was made of.
    pub fn add_baked(&mut self, name: &str, baked: BakedObject) -> Result<ObjectId> {
        let BakedObject { hidden, place, mesh, is_smooth, unwrap, uvs, image, keys, .. } = baked;
        for id in hidden {
            self.get_mut(id)?.visible = false;
        }
        let picture = self.insert_image(Picture::new(ImageId(0), name, image));
        let painted = Painted::new(picture, unwrap, &mesh, &uvs);
        let mut object = Object::new(name, Some(Shape::Mesh(mesh.into())));
        object.transform = Transform::at(place);
        object.smooth = if is_smooth { 180.0 } else { 0.0 };
        object.unwrap = Some(unwrap);
        object.painted = Some(Arc::new(painted));
        object.texture = Some(Texture::new(Pattern::Image(picture)));
        let id = self.add(object)?;
        for (name, value, moves) in keys {
            self.insert_morph(id, &name, moves)?;
            self.set_morph(id, &name, value)?;
        }
        Ok(id)
    }
}
