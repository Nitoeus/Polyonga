//! Model files: writes GLB, OBJ, STL and PNG, reads OBJ.

pub mod glb;
pub mod image;
pub mod obj;
pub mod obj_import;
pub mod stl;

use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::{Document, Evaluated, Evaluator, Object, ObjectId, paths::write_atomic, project};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Glb,
    Obj,
    /// For 3D printing, without colors.
    Stl,
}

impl Format {
    pub const ALL: [Self; 3] = [Self::Glb, Self::Obj, Self::Stl];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Obj => "obj",
            Self::Stl => "stl",
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::ALL.into_iter().find(|f| f.extension().eq_ignore_ascii_case(extension))
    }
}

/// Exports the visible model, or only `ids` with their children.
pub fn export(doc: &Document, ids: Option<&[ObjectId]>, path: &Path) -> Result<(), String> {
    let format = Format::from_path(path).ok_or("the file name must end in .glb, .obj or .stl")?;
    let selection = Selection::new(doc, ids)?;
    match format {
        Format::Glb => write_atomic(path, &glb::encode(doc, &selection)?),
        Format::Stl => write_atomic(path, &stl::encode(doc, &selection)),
        Format::Obj => {
            // Many importers cut material file names at the first space.
            let stem = path.file_stem().map(|s| s.to_string_lossy().replace(' ', "_")).unwrap_or_default();
            let material_name = format!("{stem}.mtl");
            let material_path = path.with_file_name(&material_name);
            let (obj, mtl) = obj::encode(doc, &selection, &material_name);
            write_atomic(&material_path, mtl.as_bytes())?;
            write_atomic(path, obj.as_bytes())
        }
    }
}

/// Reads a model that can be added to a project: an OBJ file or another project.
pub fn import(path: &Path) -> Result<Document, String> {
    let is = |extension: &str| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension));
    if is("obj") {
        obj_import::load(path)
    } else if is(project::EXTENSION) || is(project::OLD_EXTENSION) {
        project::load(path)
    } else {
        Err("the file must be an .obj model or a Polyonga project".into())
    }
}

/// The objects that end up in a file: visible and not a boolean operand.
pub struct Selection {
    objects: HashSet<ObjectId>,
}

impl Selection {
    pub fn new(doc: &Document, ids: Option<&[ObjectId]>) -> Result<Self, String> {
        let operands = doc.operands();
        let mut objects: HashSet<ObjectId> = match ids {
            Some(ids) => ids.iter().flat_map(|&id| doc.subtree(id)).collect(),
            None => doc.objects().iter().map(|o| o.id).collect(),
        };
        // An operand's own children are hidden together with it.
        let hidden: HashSet<ObjectId> = operands.keys().flat_map(|&id| doc.subtree(id)).collect();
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

fn evaluate(doc: &Document, evaluator: &mut Evaluator, id: ObjectId) -> Result<std::sync::Arc<Evaluated>, String> {
    let evaluated = evaluator.object(doc, id);
    match &evaluated.error {
        Some(e) => Err(format!("'{}': {e}", doc.require(id)?.name)),
        None => Ok(evaluated),
    }
}
