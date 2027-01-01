//! The finished mesh of an object.

use crate::object::Object;
use glam::{Mat4, Vec3};
use polyonga_geometry::bvh::Bvh;
use polyonga_geometry::topology::unique_edges;
use polyonga_geometry::{Bounds, DIRECT_SWATCH, Mesh, Normals, Shading, Uvs};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Number of places to remember the box around a mesh for.
const MOST_PLACES: usize = 2000;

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
    /// The same surface at rest, for one that is bent by its bones or changed by shape keys.
    pub rest: Option<Arc<Evaluated>>,
    /// What each shape key does to the points. Only set by [`Evaluator::finished`].
    ///
    /// [`Evaluator::finished`]: crate::Evaluator::finished
    pub(crate) moves: Vec<Vec<Vec3>>,
    pub(crate) tree: OnceLock<Bvh>,
    pub(crate) edges: OnceLock<Vec<(u32, u32)>>,
    /// Boxes around the mesh at the places where it was needed.
    pub(crate) bounds: Mutex<HashMap<[u32; 16], Bounds>>,
}

impl Evaluated {
    /// The mesh of an object below its modifiers, which is the one that can be edited.
    pub fn base(object: &Object) -> Self {
        let plain = Object { modifiers: Vec::new(), smooth: 0.0, morphs: None, ..object.clone() };
        crate::eval::evaluate(&plain, &[], None)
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
            rest: Some(self.rest.as_ref().unwrap_or(self).clone()),
            ..Self::default()
        }
    }

    /// The same surface with every point moved. `shading` is that of the rest.
    pub fn moved(self: &Arc<Self>, moves: &[Vec3], shading: Option<&Shading>) -> Self {
        let mut mesh = self.mesh.clone();
        mesh.positions.iter_mut().zip(moves).for_each(|(p, m)| *p += *m);
        let normals = shading.map(|s| s.normals(&mesh));
        self.bent(mesh, normals)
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

    /// Box around the mesh in the world. Asked for in every picture and for every linked copy,
    /// so the last ones are kept.
    pub(crate) fn bounds_in(&self, world: Mat4) -> Bounds {
        let mut known = self.bounds.lock().unwrap_or_else(PoisonError::into_inner);
        if known.len() > MOST_PLACES {
            known.clear();
        }
        *known
            .entry(world.to_cols_array().map(f32::to_bits))
            .or_insert_with(|| Bounds::from_points(self.mesh.positions.iter().map(|&p| world.transform_point3(p))))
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
