//! The finished mesh of an object.

use crate::object::Object;
use glam::{Mat4, Vec3};
use polyonga_geometry::bvh::Bvh;
use polyonga_geometry::topology::unique_edges;
use polyonga_geometry::{Bounds, DIRECT_SWATCH, Mesh, Normals, Uvs};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Finished mesh of one object in its local space.
#[derive(Debug, Default)]
pub struct Evaluated {
    pub mesh: Mesh,
    /// Palette index of each face.
    pub swatches: Vec<u16>,
    /// Only set for smooth objects.
    pub normals: Option<Normals>,
    /// Only set for objects that are laid flat.
    pub uvs: Option<Uvs>,
    /// Set when the places on the picture are those of the paint.
    pub keeps_paint: bool,
    /// Problem to show to the user; the mesh is then the best available result.
    pub error: Option<String>,
    /// Triangles before and after the last modifier that simplifies.
    pub reduced: Option<(usize, usize)>,
    /// The same surface at rest, for one that is bent by its bones.
    pub rest: Option<Arc<Evaluated>>,
    pub(crate) tree: OnceLock<Bvh>,
    pub(crate) edges: OnceLock<Vec<(u32, u32)>>,
    /// Box around the mesh at the place where it was needed last.
    pub(crate) bounds: Mutex<Option<(Mat4, Bounds)>>,
}

impl Evaluated {
    /// The mesh of an object below its modifiers, which is the one that can be edited.
    pub fn base(object: &Object) -> Self {
        crate::eval::evaluate(&Object { modifiers: Vec::new(), smooth: 0.0, ..object.clone() }, &[], None)
    }

    /// A plain mesh that was shaped outside of the document, for [`Evaluator::adopt`].
    pub fn finished(mesh: Mesh, swatches: Vec<u16>, normals: Option<Normals>) -> Self {
        Self { mesh, swatches, normals, ..Self::default() }
    }

    /// The same surface with its points in other places.
    pub(crate) fn bent(self: &Arc<Self>, mesh: Mesh, normals: Option<Normals>) -> Self {
        Self {
            mesh,
            normals,
            swatches: self.swatches.clone(),
            uvs: self.uvs.clone(),
            keeps_paint: self.keeps_paint,
            error: self.error.clone(),
            reduced: self.reduced,
            rest: Some(self.clone()),
            ..Self::default()
        }
    }

    /// Copy of the rest that something else may bend again, unless anyone still uses it.
    pub(crate) fn reuse(self: &mut Arc<Self>) -> Option<(&mut Mesh, Option<&mut Normals>)> {
        let this = Arc::get_mut(self)?;
        (this.tree, this.edges, this.bounds) = Default::default();
        Some((&mut this.mesh, this.normals.as_mut()))
    }

    /// Finds faces on a ray. Built when it is needed for the first time.
    pub fn tree(&self) -> &Bvh {
        self.tree.get_or_init(|| Bvh::new(&self.mesh))
    }

    /// Box around the mesh in the world. Asked for in every picture, so the last one is kept.
    pub(crate) fn bounds_in(&self, world: Mat4) -> Bounds {
        let mut last = self.bounds.lock().unwrap_or_else(PoisonError::into_inner);
        match *last {
            Some((place, bounds)) if place == world => bounds,
            _ => {
                let bounds = Bounds::from_points(self.mesh.positions.iter().map(|&p| world.transform_point3(p)));
                *last = Some((world, bounds));
                bounds
            }
        }
    }

    /// Every edge once, sorted.
    pub fn edges(&self) -> &[(u32, u32)] {
        self.edges.get_or_init(|| unique_edges(&self.mesh))
    }

    /// Normal of a corner, as it is drawn and exported.
    pub fn normal(&self, face: usize, vertex: u32) -> Vec3 {
        match &self.normals {
            Some(normals) => normals.at(&self.mesh, face, vertex),
            None => self.mesh.face_normal(face),
        }
    }

    /// Mesh whose faces carry their colors directly, independent of the object.
    pub fn baked(&self) -> Mesh {
        let mut mesh = self.mesh.clone();
        for (face, swatch) in mesh.faces.iter_mut().zip(&self.swatches) {
            face.slot = DIRECT_SWATCH | swatch;
        }
        mesh
    }

    /// Mesh whose face slots index the returned list of palette colors.
    pub fn compact(&self) -> (Mesh, Vec<u16>) {
        let mut mesh = self.mesh.clone();
        let mut used: Vec<u16> = Vec::new();
        for (face, &swatch) in mesh.faces.iter_mut().zip(&self.swatches) {
            let slot = used.iter().position(|&s| s == swatch).unwrap_or_else(|| {
                used.push(swatch);
                used.len() - 1
            });
            face.slot = slot as u16;
        }
        (mesh, used)
    }
}
