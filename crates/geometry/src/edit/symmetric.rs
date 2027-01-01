//! Running an operation on both sides of a symmetric mesh.

use super::{EditResult, MeshOp, weights};
use crate::mesh::Mesh;
use crate::sharp::edge_key;
use crate::symmetry::Plane;
use crate::topology::unique_edges;
use glam::Vec3;
use std::collections::{BTreeSet, HashMap, HashSet};

type Twins = [Option<u32>];

/// What an operation works on.
enum Elements<'a> {
    Verts(&'a mut Vec<u32>),
    Edges(&'a mut Vec<(u32, u32)>),
    Faces(&'a mut Vec<usize>),
    Edge(&'a mut (u32, u32)),
    /// Paths and whole meshes, which have no counterpart.
    None,
}

impl MeshOp {
    fn elements(&mut self) -> Elements<'_> {
        match self {
            Self::MoveVerts { verts, .. }
            | Self::TransformVerts { verts, .. }
            | Self::AlignVerts { verts, .. }
            | Self::SpreadVerts { verts, .. }
            | Self::MergeVerts { verts }
            | Self::ConnectVerts { verts }
            | Self::BevelVerts { verts, .. } => Elements::Verts(verts),
            Self::BevelEdges { edges, .. }
            | Self::ExtrudeEdges { edges, .. }
            | Self::SlideEdges { edges, .. }
            | Self::BridgeEdges { edges }
            | Self::FillHoles { edges }
            | Self::MarkEdges { edges, .. } => Elements::Edges(edges),
            Self::BridgeFaces { faces }
            | Self::ExtrudeFaces { faces, .. }
            | Self::InsetFaces { faces, .. }
            | Self::SubdivideFaces { faces }
            | Self::DeleteFaces { faces }
            | Self::FlipFaces { faces }
            | Self::PaintFaces { faces, .. }
            | Self::PlaneCut { faces, .. } => Elements::Faces(faces),
            Self::LoopCut { edge, .. } => Elements::Edge(edge),
            Self::Cut { .. } | Self::MirrorHalf { .. } => Elements::None,
        }
    }

    /// Vertices of everything the operation works on.
    fn touched(&self, mesh: &Mesh) -> BTreeSet<u32> {
        match self.clone().elements() {
            Elements::Verts(verts) => verts.iter().copied().collect(),
            Elements::Edges(edges) => edges.iter().flat_map(|&(a, b)| [a, b]).collect(),
            Elements::Faces(faces) => faces.iter().flat_map(|&f| mesh.faces[f].verts.iter().copied()).collect(),
            Elements::Edge(&mut (a, b)) => [a, b].into(),
            Elements::None => BTreeSet::new(),
        }
    }

    /// The same operation on the other side; elements without a counterpart are left out.
    fn mirrored(&self, mesh: &Mesh, twins: &Twins) -> Option<Self> {
        let twin = |v: u32| twins.get(v as usize).copied().flatten();
        let mut op = self.clone();
        match op.elements() {
            Elements::Verts(verts) => *verts = verts.iter().filter_map(|&v| twin(v)).collect(),
            Elements::Edges(edges) => {
                let known = unique_edges(mesh);
                let other = edges.iter().filter_map(|&(a, b)| Some(edge_key(twin(a)?, twin(b)?)));
                *edges = other.filter(|e| known.binary_search(e).is_ok()).collect();
            }
            Elements::Faces(faces) => *faces = twin_faces(mesh, faces, &twin),
            Elements::Edge(edge) => *edge = (twin(edge.0)?, twin(edge.1)?),
            Elements::None => return None,
        }
        Some(op)
    }

    /// Does the same on the other side of the plane. Cuts along a path stay on their side.
    pub fn apply_symmetric(&self, mesh: &Mesh, plane: Option<Plane>) -> Result<EditResult, String> {
        let Some(plane) = plane else { return self.apply(mesh) };
        self.check(mesh)?;
        let twins = plane.twins(mesh);
        let radius = match self {
            Self::MoveVerts { radius, .. } | Self::TransformVerts { radius, .. } => Some(*radius),
            Self::AlignVerts { .. } | Self::SpreadVerts { .. } | Self::SlideEdges { .. } => Some(0.0),
            _ => None,
        };
        let touched = self.touched(mesh);
        if let Some(radius) = radius {
            let mut result = self.apply(mesh)?;
            let verts: Vec<u32> = touched.into_iter().collect();
            plane.follow(mesh, &mut result.mesh, &weights(mesh, &verts, radius), &twins);
            return Ok(result);
        }
        let Some(other) = self.mirrored(mesh, &twins) else { return self.apply(mesh) };
        let mut result = match self {
            Self::MergeVerts { .. } if touched.is_disjoint(&other.touched(mesh)) => self.then(&other, mesh)?,
            Self::ConnectVerts { .. } | Self::BridgeEdges { .. } | Self::BridgeFaces { .. } => {
                self.then(&other, mesh)?
            }
            Self::LoopCut { edge: (a, b), position } if other.touched(mesh) == touched => {
                self.cut_both_ends(mesh, (*a, *b), *position)?
            }
            Self::LoopCut { .. } => self.then(&other, mesh)?,
            _ => {
                let mut op = self.joined(other);
                if let Self::PlaneCut { axis, at, .. } = &mut op
                    && *axis == plane.axis
                {
                    let opposite: Vec<f32> = at.iter().map(|at| 2.0 * plane.at - at).collect();
                    at.extend(opposite);
                }
                op.apply(mesh)?
            }
        };
        result.keep_side(plane, touched.iter().map(|&v| mesh.positions[v as usize]));
        Ok(result)
    }

    /// One operation for the elements of both.
    fn joined(&self, mut other: Self) -> Self {
        fn join<T: Ord + Copy>(all: &mut Vec<T>, more: &[T]) {
            all.extend(more);
            all.sort_unstable();
            all.dedup();
        }
        let mut op = self.clone();
        match (op.elements(), other.elements()) {
            (Elements::Verts(all), Elements::Verts(more)) => join(all, more),
            (Elements::Edges(all), Elements::Edges(more)) => {
                all.iter_mut().for_each(|e| *e = edge_key(e.0, e.1));
                join(all, more);
            }
            (Elements::Faces(all), Elements::Faces(more)) => join(all, more),
            _ => {}
        }
        op
    }

    /// Runs this operation and then the other one, whose elements are found again by their
    /// place. Nothing more happens when the first one already changed them.
    fn then(&self, other: &Self, mesh: &Mesh) -> Result<EditResult, String> {
        let mut first = self.apply(mesh)?;
        let verts = other.touched(mesh);
        if verts == self.touched(mesh) {
            return Ok(first);
        }
        let key = |p: Vec3| p.to_array().map(f32::to_bits);
        let wanted: HashMap<_, u32> = verts.iter().map(|&v| (key(mesh.positions[v as usize]), v)).collect();
        let found = first.mesh.positions.iter().enumerate();
        let new: HashMap<u32, u32> = found.filter_map(|(i, &p)| Some((*wanted.get(&key(p))?, i as u32))).collect();
        let mut op = other.clone();
        let renamed = |v: u32| new.get(&v).copied();
        let is_complete = match op.elements() {
            Elements::Verts(list) => rename(list, renamed),
            Elements::Edges(list) => {
                rename(list, |(a, b)| Some(edge_key(renamed(a)?, renamed(b)?))) && has_edges(&first.mesh, list)
            }
            Elements::Faces(list) => {
                let count = list.len();
                let sets = list.iter().filter_map(|&f| mesh.faces[f].verts.iter().map(|&v| renamed(v)).collect());
                *list = find_faces(&first.mesh, sets.collect());
                list.len() == count
            }
            Elements::Edge(edge) => match (renamed(edge.0), renamed(edge.1)) {
                (Some(a), Some(b)) => {
                    *edge = (a, b);
                    has_edges(&first.mesh, &[edge_key(a, b)])
                }
                _ => false,
            },
            Elements::None => false,
        };
        if is_complete {
            // What the first one made is selected; the second one only follows.
            first.mesh = op.apply(&first.mesh)?.mesh;
        }
        Ok(first)
    }

    /// Loop cut through an edge that crosses the plane: one cut on each side of it.
    fn cut_both_ends(&self, mesh: &Mesh, (a, b): (u32, u32), position: f32) -> Result<EditResult, String> {
        let first = self.apply(mesh)?;
        let position = position.clamp(0.02, 0.98);
        if (position - 0.5).abs() < 0.005 {
            return Ok(first);
        }
        let middle = mesh.positions[a as usize].lerp(mesh.positions[b as usize], position);
        let distance = |v: &u32| first.mesh.positions[*v as usize].distance_squared(middle);
        let new = (0..first.mesh.positions.len() as u32).min_by(|x, y| distance(x).total_cmp(&distance(y)));
        let Some(new) = new else { return Ok(first) };
        let (edge, position) = if position < 0.5 {
            ((new, b), (1.0 - 2.0 * position) / (1.0 - position))
        } else {
            ((a, new), (1.0 - position) / position)
        };
        // Vertices keep their order when others are added, but not when some were dropped.
        if !has_edges(&first.mesh, &[edge_key(edge.0, edge.1)]) {
            return Ok(first);
        }
        Self::LoopCut { edge, position }.apply(&first.mesh)
    }
}

impl EditResult {
    /// Only selects results on the side where all of the given places are, if there is one.
    fn keep_side(&mut self, plane: Plane, places: impl Iterator<Item = Vec3>) {
        let near = self.mesh.bounds().size().max_element() * 1e-3;
        let sides = places.map(|p| plane.side(p));
        let (low, high) = sides.fold((0.0_f32, 0.0_f32), |(low, high), s| (low.min(s), high.max(s)));
        let sign = match (low < -near, high > near) {
            (false, true) => 1.0,
            (true, false) => -1.0,
            _ => return,
        };
        let mesh = &self.mesh;
        let is_kept = |p: Vec3| plane.side(p) * sign > -near;
        let at = |v: u32| mesh.positions[v as usize];
        self.verts.retain(|&v| is_kept(at(v)));
        self.edges.retain(|&(a, b)| is_kept((at(a) + at(b)) * 0.5));
        self.faces.retain(|&f| is_kept(mesh.face_center(f)));
    }
}

/// False when something has no new name.
fn rename<T: Copy>(list: &mut [T], new: impl Fn(T) -> Option<T>) -> bool {
    list.iter_mut().all(|item| new(*item).map(|new| *item = new).is_some())
}

fn has_edges(mesh: &Mesh, edges: &[(u32, u32)]) -> bool {
    let known = unique_edges(mesh);
    edges.iter().all(|e| known.binary_search(e).is_ok())
}

fn twin_faces(mesh: &Mesh, faces: &[usize], twin: &impl Fn(u32) -> Option<u32>) -> Vec<usize> {
    find_faces(mesh, faces.iter().filter_map(|&f| mesh.faces[f].verts.iter().map(|&v| twin(v)).collect()).collect())
}

/// Faces that consist of the given vertices, in any order.
fn find_faces(mesh: &Mesh, sets: Vec<Vec<u32>>) -> Vec<usize> {
    let corners: HashSet<u32> = sets.iter().flatten().copied().collect();
    let sorted = |mut verts: Vec<u32>| {
        verts.sort_unstable();
        verts
    };
    let wanted: HashSet<Vec<u32>> = sets.into_iter().map(sorted).collect();
    let is_wanted = |verts: &[u32]| verts.iter().all(|v| corners.contains(v)) && wanted.contains(&sorted(verts.into()));
    (0..mesh.faces.len()).filter(|&f| is_wanted(&mesh.faces[f].verts)).collect()
}
