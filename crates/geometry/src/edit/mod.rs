//! Direct changes of points, edges and faces.

mod bridge;
mod choose;
mod corners;
mod faces;
mod half;
mod knife;
mod loops;
mod op;
mod place;
mod plane_cut;
mod slide;
mod soft;
mod symmetric;

pub use bridge::outward;
pub use choose::{Likeness, Reach};
pub use faces::region_border;
pub use knife::CutPoint;
pub use loops::edge_loop;
pub use op::MeshOp;
pub use place::Place;
pub use slide::{MAX_SLIDE, SlideWay, slide_way};
pub use soft::weights;

pub(crate) use faces::subdivide;

use crate::bevel::bevel_edges;
use crate::check::fill_holes;
use crate::mesh::{DIRECT_SWATCH, Mesh};
use crate::sharp::edge_key;
use crate::symmetry::Plane;
use glam::{EulerRot, Quat, Vec3};
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Debug, Default)]
pub struct EditResult {
    pub mesh: Mesh,
    /// What to select after the edit.
    pub faces: Vec<usize>,
    pub edges: Vec<(u32, u32)>,
    pub verts: Vec<u32>,
}

impl MeshOp {
    pub fn apply(&self, mesh: &Mesh) -> Result<EditResult, String> {
        self.check(mesh)?;
        let mut result = EditResult { mesh: mesh.clone(), ..EditResult::default() };
        let out = &mut result.mesh;
        match self {
            Self::MoveVerts { verts, offset, radius } => {
                for (v, weight) in weights(mesh, verts, *radius) {
                    out.positions[v as usize] += *offset * weight;
                }
                result.verts.clone_from(verts);
            }
            Self::TransformVerts { verts, scale, rotation, radius } => {
                let center = center_of(mesh, verts);
                let [x, y, z] = rotation.to_array().map(f32::to_radians);
                let turn = Quat::from_euler(EulerRot::YXZ, y, x, z);
                for (v, weight) in weights(mesh, verts, *radius) {
                    let p = &mut out.positions[v as usize];
                    *p = p.lerp(center + turn * ((*p - center) * *scale), weight);
                }
                result.verts.clone_from(verts);
            }
            Self::AlignVerts { verts, axis, place } => {
                place::align(out, verts, *axis, *place);
                result.verts.clone_from(verts);
            }
            Self::SpreadVerts { verts, axis } => {
                place::spread(out, verts, *axis)?;
                result.verts.clone_from(verts);
            }
            Self::MirrorHalf { axis, at, positive } => {
                let plane = at.map_or_else(|| Plane::best(mesh, *axis), |at| Plane { axis: *axis, at });
                *out = half::mirror_half(mesh, plane, *positive)?;
            }
            Self::MergeVerts { verts } => merge(out, verts),
            Self::ConnectVerts { verts } => result.edges = knife::connect(out, verts)?,
            Self::BevelVerts { verts, width } => *out = corners::cut_corners(mesh, verts, *width)?,
            Self::BevelEdges { edges, width, rounds } => *out = bevel_edges(mesh, edges, *width, *rounds)?,
            Self::ExtrudeEdges { edges, distance } => {
                (*out, result.edges) = bridge::extrude_edges(mesh, edges, *distance)?;
            }
            Self::BridgeEdges { edges } => *out = bridge::bridge_edges(mesh, edges)?,
            Self::BridgeFaces { faces } => *out = bridge::bridge_faces(mesh, faces)?,
            Self::FillHoles { edges } => {
                let wanted: BTreeSet<_> = edges.iter().map(|&(a, b)| edge_key(a, b)).collect();
                let before = out.faces.len();
                fill_holes(out, |edge| wanted.is_empty() || wanted.contains(&edge));
                if out.faces.len() == before {
                    return Err("there is no hole here".into());
                }
                result.faces = (before..out.faces.len()).collect();
            }
            Self::MarkEdges { edges, sharp } => {
                for &(a, b) in edges {
                    if *sharp {
                        out.sharp.insert(edge_key(a, b));
                    } else {
                        out.sharp.remove(&edge_key(a, b));
                    }
                }
                result.edges = edges.iter().map(|&(a, b)| edge_key(a, b)).collect();
            }
            Self::Cut { points } => result.edges = knife::cut(out, points)?,
            Self::PlaneCut { axis, at, faces } => {
                (*out, result.edges) = plane_cut::plane_cut(mesh, *axis, at, faces)?;
            }
            Self::SlideEdges { edges, position } => {
                slide::slide(out, edges, *position)?;
                result.edges = edges.iter().map(|&(a, b)| edge_key(a, b)).collect();
            }
            Self::ExtrudeFaces { faces, distance } => {
                *out = faces::extrude(mesh, faces, *distance);
                result.faces.clone_from(faces);
            }
            Self::InsetFaces { faces, amount, together } => {
                *out = if *together {
                    faces::inset_region(mesh, faces, *amount)?
                } else {
                    faces::inset(mesh, faces, *amount)
                };
                result.faces.clone_from(faces);
            }
            Self::SubdivideFaces { faces } => *out = subdivide(mesh, faces),
            Self::DeleteFaces { faces } => {
                let gone: HashSet<_> = faces.iter().copied().collect();
                let mut index = 0..;
                out.faces.retain(|_| index.next().is_some_and(|i: usize| !gone.contains(&i)));
                out.drop_unused();
            }
            Self::FlipFaces { faces } => {
                faces.iter().for_each(|&f| out.faces[f].verts.reverse());
                result.faces.clone_from(faces);
            }
            Self::PaintFaces { faces, swatch } => {
                faces.iter().for_each(|&f| out.faces[f].slot = DIRECT_SWATCH | swatch);
                result.faces.clone_from(faces);
            }
            Self::LoopCut { edge, position } => *out = loops::loop_cut(mesh, *edge, position.clamp(0.02, 0.98))?,
        }
        result.mesh.prune_sharp();
        Ok(result)
    }
}

pub fn center_of(mesh: &Mesh, verts: &[u32]) -> Vec3 {
    let set: BTreeSet<u32> = verts.iter().copied().collect();
    set.iter().map(|&v| mesh.positions[v as usize]).sum::<Vec3>() / set.len().max(1) as f32
}

fn merge(mesh: &mut Mesh, verts: &[u32]) {
    let set: BTreeSet<u32> = verts.iter().copied().collect();
    let Some(&first) = set.first() else { return };
    mesh.positions[first as usize] = center_of(mesh, verts);
    mesh.remap(|v| if set.contains(&v) { first } else { v });
    mesh.drop_degenerate();
}
