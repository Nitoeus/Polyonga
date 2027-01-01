use super::{CutPoint, Place};
use crate::mesh::Mesh;
use crate::modifiers::Axis;
use crate::sharp::edge_key;
use crate::topology::unique_edges;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Direct mesh edits. Indices refer to the mesh before the edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum MeshOp {
    MoveVerts {
        verts: Vec<u32>,
        offset: Vec3,
        /// Vertices up to this far away follow, less with growing distance.
        #[serde(default)]
        radius: f32,
    },
    /// Scales and rotates (degrees) vertices around their center.
    TransformVerts {
        verts: Vec<u32>,
        #[serde(default = "ones")]
        scale: Vec3,
        #[serde(default)]
        rotation: Vec3,
        #[serde(default)]
        radius: f32,
    },
    /// Moves vertices to one height along an axis, which makes them flat.
    AlignVerts {
        verts: Vec<u32>,
        axis: Axis,
        place: Place,
    },
    /// Equal steps between vertices along an axis.
    SpreadVerts {
        verts: Vec<u32>,
        axis: Axis,
    },
    /// Replaces one half of the mesh by the mirrored other one.
    MirrorHalf {
        axis: Axis,
        /// Place of the mirror; found by itself when omitted.
        #[serde(default)]
        at: Option<f32>,
        /// Which half stays: the one with the higher coordinates, or the other.
        #[serde(default = "yes")]
        positive: bool,
    },
    MergeVerts {
        verts: Vec<u32>,
    },
    /// Splits the faces between the vertices.
    ConnectVerts {
        verts: Vec<u32>,
    },
    /// Cuts off corners.
    BevelVerts {
        verts: Vec<u32>,
        width: f32,
    },
    /// Rounds edges with `rounds` strips.
    BevelEdges {
        edges: Vec<(u32, u32)>,
        width: f32,
        #[serde(default = "one")]
        rounds: u32,
    },
    /// Adds faces along open edges.
    ExtrudeEdges {
        edges: Vec<(u32, u32)>,
        distance: f32,
    },
    /// Moves rows of edges along the faces beside them: `position` 1 is the next edge toward
    /// higher coordinates, -1 the one on the other side.
    SlideEdges {
        edges: Vec<(u32, u32)>,
        position: f32,
    },
    /// Connects two rows of open edges.
    BridgeEdges {
        edges: Vec<(u32, u32)>,
    },
    /// Replaces two separate groups of faces by a tunnel between them.
    BridgeFaces {
        faces: Vec<usize>,
    },
    /// Closes the holes at the given edges, or all holes.
    FillHoles {
        #[serde(default)]
        edges: Vec<(u32, u32)>,
    },
    /// Keeps edges sharp on smooth objects, or lets the angle decide again.
    MarkEdges {
        edges: Vec<(u32, u32)>,
        #[serde(default = "yes")]
        sharp: bool,
    },
    /// Cuts faces along a path. Points that follow each other have to touch a common face.
    Cut {
        points: Vec<CutPoint>,
    },
    /// Straight cuts at places along an axis, through the given faces or the whole mesh.
    PlaneCut {
        axis: Axis,
        at: Vec<f32>,
        #[serde(default)]
        faces: Vec<usize>,
    },
    ExtrudeFaces {
        faces: Vec<usize>,
        distance: f32,
    },
    InsetFaces {
        faces: Vec<usize>,
        /// Part of the way to the middle of each face; a distance when they move `together`.
        amount: f32,
        #[serde(default)]
        together: bool,
    },
    SubdivideFaces {
        faces: Vec<usize>,
    },
    DeleteFaces {
        faces: Vec<usize>,
    },
    FlipFaces {
        faces: Vec<usize>,
    },
    /// Colors faces with a palette swatch.
    PaintFaces {
        faces: Vec<usize>,
        swatch: u16,
    },
    /// Cuts through a strip of quads, starting at an edge; `position` is 0..1 along it.
    LoopCut {
        edge: (u32, u32),
        #[serde(default = "half")]
        position: f32,
    },
}

fn ones() -> Vec3 {
    Vec3::ONE
}

fn one() -> u32 {
    1
}

fn half() -> f32 {
    0.5
}

fn yes() -> bool {
    true
}

/// Places of one plane cut.
const MAX_PLACES: usize = 100;

impl MeshOp {
    /// Reports elements that do not exist and numbers that make no sense.
    pub(super) fn check(&self, mesh: &Mesh) -> Result<(), String> {
        let (mut verts, mut edges, mut faces): (&[u32], &[(u32, u32)], &[usize]) = (&[], &[], &[]);
        let mut numbers = Vec3::ZERO;
        match self {
            Self::MoveVerts { verts: v, offset, radius } => {
                verts = v;
                numbers = *offset + *radius;
            }
            Self::TransformVerts { verts: v, scale, rotation, radius } => {
                verts = v;
                numbers = *scale + *rotation + *radius;
            }
            Self::MergeVerts { verts: v }
            | Self::ConnectVerts { verts: v }
            | Self::AlignVerts { verts: v, .. }
            | Self::SpreadVerts { verts: v, .. } => verts = v,
            Self::MirrorHalf { at, .. } => numbers.x = at.unwrap_or_default(),
            Self::BevelVerts { verts: v, width } => {
                verts = v;
                numbers.x = *width;
            }
            Self::BevelEdges { edges: e, width: number, .. }
            | Self::ExtrudeEdges { edges: e, distance: number }
            | Self::SlideEdges { edges: e, position: number } => {
                edges = e;
                numbers.x = *number;
            }
            Self::BridgeEdges { edges: e } | Self::FillHoles { edges: e } | Self::MarkEdges { edges: e, .. } => {
                edges = e
            }
            Self::ExtrudeFaces { faces: f, distance: number } | Self::InsetFaces { faces: f, amount: number, .. } => {
                faces = f;
                numbers.x = *number;
            }
            Self::PlaneCut { at, faces: f, .. } => {
                if at.len() > MAX_PLACES {
                    return Err("one step can cut at up to 100 places".into());
                }
                faces = f;
                numbers.x = at.iter().sum();
            }
            Self::BridgeFaces { faces: f }
            | Self::SubdivideFaces { faces: f }
            | Self::DeleteFaces { faces: f }
            | Self::FlipFaces { faces: f }
            | Self::PaintFaces { faces: f, .. } => faces = f,
            Self::LoopCut { position, .. } => numbers.x = *position,
            Self::Cut { points } => return points.iter().try_for_each(|p| p.check(mesh)),
        }
        if !numbers.is_finite() {
            return Err("the numbers of the operation have to be finite".into());
        }
        if verts.iter().any(|&v| v as usize >= mesh.positions.len()) {
            return Err(format!("vertex index out of range (mesh has {})", mesh.positions.len()));
        }
        if faces.iter().any(|&f| f >= mesh.faces.len()) {
            return Err(format!("face index out of range (mesh has {})", mesh.faces.len()));
        }
        if !edges.is_empty() {
            let known = unique_edges(mesh);
            if edges.iter().any(|&(a, b)| known.binary_search(&edge_key(a, b)).is_err()) {
                return Err("the edge does not exist".into());
            }
        }
        Ok(())
    }
}
