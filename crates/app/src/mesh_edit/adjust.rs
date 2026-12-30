use glam::Vec3;
use polyonga_core::geometry::bevel::MAX_ROUNDS;
use polyonga_core::geometry::edit::{outward, region_border};
use polyonga_core::geometry::topology::EdgeMap;
use polyonga_core::geometry::{Mesh, MeshOp, Plane};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// Line in the space of the mesh along which the amount of an operation can be dragged.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    /// Place for the amount zero.
    pub base: Vec3,
    /// Way for the amount one.
    pub step: Vec3,
}

/// An operation whose amount can still be changed.
pub struct Adjust {
    start: Arc<Mesh>,
    pub op: MeshOp,
    symmetry: Option<Plane>,
    /// Project revision made by the operation; any other change ends the adjustment.
    pub(super) revision: u64,
    pub grip: Option<Grip>,
}

impl Adjust {
    /// `None` for operations without an amount.
    pub(super) fn new(start: Arc<Mesh>, op: MeshOp, symmetry: Option<Plane>, revision: u64) -> Option<Self> {
        let grip = grip(&start, &op).filter(|g| g.step.length_squared() > 1e-12);
        let mut adjust = Self { start, op, symmetry, revision, grip };
        adjust.value().is_some().then_some(adjust)
    }

    pub(super) fn apply(&self) -> Result<Mesh, String> {
        Ok(self.op.apply_symmetric(&self.start, self.symmetry)?.mesh)
    }

    /// Key of the name, the amount and its limits.
    pub fn value(&mut self) -> Option<(&'static str, &mut f32, RangeInclusive<f32>)> {
        const LENGTH: RangeInclusive<f32> = 0.001..=100.0;
        match &mut self.op {
            MeshOp::ExtrudeFaces { distance, .. } | MeshOp::ExtrudeEdges { distance, .. } => {
                Some(("mesh.distance", distance, -100.0..=100.0))
            }
            MeshOp::InsetFaces { amount, together: true, .. } => Some(("mesh.distance", amount, LENGTH)),
            MeshOp::InsetFaces { amount, .. } => Some(("mesh.amount", amount, 0.01..=0.99)),
            MeshOp::BevelEdges { width, .. } | MeshOp::BevelVerts { width, .. } => Some(("mesh.width", width, LENGTH)),
            MeshOp::LoopCut { position, .. } => Some(("mesh.position", position, 0.02..=0.98)),
            _ => None,
        }
    }

    pub fn rounds(&mut self) -> Option<(&mut u32, RangeInclusive<u32>)> {
        match &mut self.op {
            MeshOp::BevelEdges { rounds, .. } => Some((rounds, 1..=MAX_ROUNDS)),
            _ => None,
        }
    }
}

fn grip(mesh: &Mesh, op: &MeshOp) -> Option<Grip> {
    let at = |v: u32| mesh.positions[v as usize];
    let middle = |(a, b): (u32, u32)| (at(a) + at(b)) * 0.5;
    let beyond = |(a, b): (u32, u32)| {
        let map = EdgeMap::new(mesh);
        let side = |a, b| map.face(a, b).map(|f| outward(mesh, f, (a, b)));
        side(a, b).or_else(|| side(b, a))
    };
    match op {
        MeshOp::ExtrudeFaces { faces, .. } => {
            let base = faces.iter().map(|&f| mesh.face_center(f)).sum::<Vec3>() / faces.len().max(1) as f32;
            Some(Grip { base, step: faces.iter().map(|&f| mesh.face_normal(f)).sum::<Vec3>().normalize_or_zero() })
        }
        MeshOp::InsetFaces { faces, together: true, .. } => {
            let edge = *region_border(mesh, faces).first()?;
            let face = faces.iter().find(|&&f| mesh.faces[f].edges().any(|e| e == edge))?;
            Some(Grip { base: middle(edge), step: -outward(mesh, *face, edge) })
        }
        MeshOp::InsetFaces { faces, .. } => {
            let &face = faces.first()?;
            let base = middle(mesh.faces[face].edges().next()?);
            Some(Grip { base, step: mesh.face_center(face) - base })
        }
        MeshOp::BevelEdges { edges, .. } => {
            let &edge = edges.first()?;
            Some(Grip { base: middle(edge), step: -beyond(edge)? })
        }
        MeshOp::ExtrudeEdges { edges, .. } => {
            let &edge = edges.first()?;
            Some(Grip { base: middle(edge), step: beyond(edge)? })
        }
        MeshOp::BevelVerts { verts, .. } => {
            let &v = verts.first()?;
            let (_, other) = mesh.faces.iter().flat_map(|f| f.edges()).find(|e| e.0 == v)?;
            Some(Grip { base: at(v), step: (at(other) - at(v)).normalize_or_zero() })
        }
        MeshOp::LoopCut { edge: (a, b), .. } => Some(Grip { base: at(*a), step: at(*b) - at(*a) }),
        _ => None,
    }
}
