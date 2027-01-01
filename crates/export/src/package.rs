//! Everything that goes into the files of a GLB or FBX export.

use crate::collision::{Body, bodies};
use crate::file::{File, save};
use crate::model::Model;
use crate::options::{Engine, Options, Pivot, Summary};
use crate::picture::Pictures;
use crate::skeleton::moved_bones;
use crate::{Format, Selection, fbx, glb, lod};
use glam::{Mat4, Vec3};
use polyonga_core::{Document, ObjectId, Palette};
use std::path::{Path, PathBuf};

/// A model that is ready to be written. Later changes to the project do not matter.
pub struct Package {
    pub(crate) doc: Document,
    pub(crate) selection: Selection,
    pub(crate) options: Options,
    /// The model itself, followed by its versions for far away.
    pub levels: Vec<Model>,
    pub bodies: Vec<Body>,
    /// Leads from the project to the file.
    pub(crate) place: Mat4,
}

impl Package {
    /// The visible model, or only `ids` with their children.
    pub fn new(doc: &Document, ids: Option<&[ObjectId]>, options: Options) -> Result<Self, String> {
        Self::of(doc, Selection::new(doc, ids)?, options)
    }

    pub(crate) fn of(doc: &Document, selection: Selection, options: Options) -> Result<Self, String> {
        let options = options.check();
        let doc = &*doc.at_rest();
        let model = Model::new(doc, &selection, options.skeleton, true)?;
        let bounds = model.bounds();
        let pivot = match options.pivot {
            Pivot::Keep => Vec3::ZERO,
            Pivot::Bottom => bounds.center().with_y(bounds.min.y),
            Pivot::Center => bounds.center(),
        };
        let place = Mat4::from_scale(Vec3::splat(options.scale)) * Mat4::from_translation(-pivot);
        let bodies = bodies(&model, options, place);
        let mut levels = lod::levels(&model, options.levels);
        levels.insert(0, model);
        Ok(Self { doc: doc.clone(), selection, options, levels, bodies, place })
    }

    pub fn palette(&self) -> &Palette {
        &self.doc.palette
    }

    pub fn options(&self) -> Options {
        self.options
    }

    pub fn summary(&self) -> Summary {
        let triangles = self.levels.iter().map(Model::triangles);
        let mut out = Summary {
            triangles: self.levels[0].triangles(),
            levels: triangles.skip(1).collect(),
            bodies: self.bodies.len(),
            ..Summary::default()
        };
        for rig in self.roots().into_iter().filter_map(|id| self.doc.get(id)?.rig.as_ref()) {
            out.bones += rig.bones().len();
            out.clips += if moved_bones(rig).is_empty() && rig.shapes().is_empty() { 0 } else { rig.clips().len() };
        }
        out
    }

    /// Objects whose skeletons are in the files.
    pub(crate) fn roots(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> =
            self.levels[0].parts.values().filter_map(|p| Some(p.hold.as_ref()?.root)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Names of all files with a model for the name of the first one.
    pub fn paths(path: &Path, options: Options) -> Vec<PathBuf> {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let further = (1..=options.check().levels).map(|i| path.with_file_name(format!("{stem}_LOD{i}.{ending}")));
        std::iter::once(path.to_owned()).chain(further).collect()
    }

    /// All files: the model at `path`, its versions for far away and pictures that have to be
    /// next to them. The ending of the path decides about the format.
    pub fn files(&self, path: &Path) -> Result<Vec<File>, String> {
        let format = Format::from_path(path).filter(|f| f.is_complete());
        let format = format.ok_or("the file name must end in .glb, .fbx, .obj or .stl")?;
        let stem = |path: &Path| path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut pictures = Pictures::of(&stem(path));
        let mut files = Vec::new();
        for (level, path) in Self::paths(path, self.options).into_iter().enumerate() {
            let bytes = match format {
                Format::Fbx => fbx::write(self, level, &stem(&path), &mut pictures)?,
                _ => glb::write(self, level, &stem(&path))?,
            };
            files.push(File { path, bytes, is_picture: false });
        }
        // Unity shows no pictures from inside of an FBX file, but finds those next to it.
        if format == Format::Fbx && self.options.engine == Engine::Unity {
            let mut pictures: Vec<_> = pictures.saved.into_values().collect();
            pictures.sort_by(|a, b| a.name.cmp(&b.name));
            files.extend(pictures.into_iter().map(|p| File {
                path: path.with_file_name(format!("{}.png", p.name)),
                bytes: p.png,
                is_picture: true,
            }));
        }
        Ok(files)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        save(&self.files(path)?)
    }
}
