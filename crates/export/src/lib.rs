//! Model files: writes GLB, FBX, OBJ, STL and PNG, reads GLB, FBX and OBJ.

mod collision;
mod curve;
pub mod fbx;
pub mod fbx_import;
mod file;
pub mod glb;
pub mod glb_import;
pub mod image;
mod keys;
mod lod;
mod model;
mod names;
pub mod obj;
pub mod obj_import;
mod options;
mod package;
mod picture;
mod skeleton;
pub mod stl;

pub use collision::Body;
pub use file::{File, in_the_way, save};
pub use glb_import::Imported;
pub use model::{Key, Model, Part};
pub use options::{Collision, Engine, MAX_LEVELS, Options, Pivot, Summary};
pub use package::Package;

use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::{Document, Evaluated, Object, ObjectId, paths::write_atomic, project};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Glb,
    Fbx,
    Obj,
    /// For 3D printing, without colors.
    Stl,
}

impl Format {
    pub const ALL: [Self; 4] = [Self::Glb, Self::Fbx, Self::Obj, Self::Stl];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Fbx => "fbx",
            Self::Obj => "obj",
            Self::Stl => "stl",
        }
    }

    /// Whether files hold everything that [`Options`] are about, and not only the surface.
    pub fn is_complete(self) -> bool {
        matches!(self, Self::Glb | Self::Fbx)
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::ALL.into_iter().find(|f| f.extension().eq_ignore_ascii_case(extension))
    }
}

/// Exports the visible model, or only `ids` with their children. The options are for GLB and FBX.
pub fn export(doc: &Document, ids: Option<&[ObjectId]>, path: &Path, options: Options) -> Result<Summary, String> {
    let doc = &*doc.at_rest();
    let format = Format::from_path(path).ok_or("the file name must end in .glb, .fbx, .obj or .stl")?;
    if format.is_complete() {
        let package = Package::new(doc, ids, options)?;
        package.write(path)?;
        return Ok(package.summary());
    }
    let selection = Selection::new(doc, ids)?;
    if format == Format::Stl {
        write_atomic(path, &stl::encode(doc, &selection))?;
    } else {
        // Many importers cut material file names at the first space.
        let stem = path.file_stem().map(|s| s.to_string_lossy().replace(' ', "_")).unwrap_or_default();
        let material_name = format!("{stem}.mtl");
        let (obj, mtl) = obj::encode(doc, &selection, &material_name);
        write_atomic(&path.with_file_name(&material_name), mtl.as_bytes())?;
        write_atomic(path, obj.as_bytes())?;
    }
    Ok(Summary { triangles: Model::new(doc, &selection, false, false)?.triangles(), ..Summary::default() })
}

/// Endings of the model files that [`import`] reads besides projects.
pub const MODELS: [&str; 3] = ["glb", "fbx", "obj"];

/// Reads a model that can be added to a project: a GLB, FBX or OBJ file or another project.
pub fn import(path: &Path) -> Result<Imported, String> {
    let plain = |doc| Imported { doc, notes: Vec::new() };
    let is = |extension: &str| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension));
    if is("glb") {
        glb_import::load(path)
    } else if is("fbx") {
        fbx_import::load(path)
    } else if is("obj") {
        obj_import::load(path).map(plain)
    } else if is(project::EXTENSION) || is(project::OLD_EXTENSION) {
        project::load(path).map(plain)
    } else {
        Err("the file must be a .glb, .fbx or .obj model or a Polyonga project".into())
    }
}

/// The objects that end up in a file: visible and not a boolean operand.
#[derive(Clone)]
pub struct Selection {
    objects: HashSet<ObjectId>,
}

impl Selection {
    pub fn new(doc: &Document, ids: Option<&[ObjectId]>) -> Result<Self, String> {
        let operands = doc.operands();
        let mut objects: HashSet<ObjectId> = match ids {
            Some(ids) => doc.subtrees(ids),
            None => doc.objects().iter().map(|o| o.id).collect(),
        };
        // An operand's own children are hidden together with it.
        let hidden = doc.subtrees(&operands.keys().copied().collect::<Vec<_>>());
        objects.retain(|id| doc.is_shown(*id) && !hidden.contains(id));
        if !objects.iter().any(|&id| doc.get(id).is_some_and(|o| !o.is_group())) {
            return Err("there is nothing visible to export".into());
        }
        Ok(Self { objects })
    }

    pub fn contains(&self, id: ObjectId) -> bool {
        self.objects.contains(&id)
    }

    /// Selected objects whose parent is not part of the selection.
    fn roots<'a>(&'a self, doc: &'a Document) -> impl Iterator<Item = &'a Object> {
        doc.objects()
            .iter()
            .filter(|o| self.contains(o.id) && !o.parent.is_some_and(|p| self.contains(p)))
            .map(|o| &**o)
    }
}

/// Triangles of one object, sorted by palette swatch.
fn triangles_by_swatch(evaluated: &Evaluated) -> BTreeMap<u16, Vec<(usize, [u32; 3])>> {
    let mut out: BTreeMap<u16, Vec<(usize, [u32; 3])>> = BTreeMap::new();
    for (i, face) in evaluated.mesh.faces.iter().enumerate() {
        let list = out.entry(evaluated.swatches[i]).or_default();
        list.extend(triangulate(&evaluated.mesh, &face.verts).into_iter().map(|t| (i, t)));
    }
    out
}
