//! Editing single vertices, edges and faces of an object.

use glam::{Mat4, Vec3};
use polyonga_core::geometry::topology::unique_edges;
use polyonga_core::geometry::{Mesh, MeshOp, Shape};
use polyonga_core::{Document, ObjectId, Session};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Vertex,
    Edge,
    Face,
}

impl Element {
    pub const ALL: [Self; 3] = [Self::Vertex, Self::Edge, Self::Face];
}

/// One picked element of the current kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Vertex(u32),
    Edge((u32, u32)),
    Face(usize),
}

/// An operation whose amount can still be changed.
pub struct Adjust {
    start: Arc<Mesh>,
    pub op: MeshOp,
    /// Project revision made by the operation; any other change ends the adjustment.
    revision: u64,
}

impl Adjust {
    pub fn value(&mut self) -> Option<(&'static str, &mut f32)> {
        match &mut self.op {
            MeshOp::ExtrudeFaces { distance, .. } => Some(("mesh.distance", distance)),
            MeshOp::InsetFaces { amount, .. } => Some(("mesh.amount", amount)),
            MeshOp::LoopCut { position, .. } => Some(("mesh.position", position)),
            _ => None,
        }
    }
}

pub struct MeshEdit {
    pub id: ObjectId,
    pub element: Element,
    pub verts: BTreeSet<u32>,
    pub edges: BTreeSet<(u32, u32)>,
    pub faces: BTreeSet<usize>,
    pub adjust: Option<Adjust>,
}

impl MeshEdit {
    /// Turns the object into a plain mesh and starts editing it.
    pub fn start(session: &mut Session, id: ObjectId, evaluated: &polyonga_core::Evaluated) -> Result<Self, String> {
        session.edit(|doc| doc.make_editable(id, evaluated))?;
        session.selection = vec![id];
        Ok(Self {
            id,
            element: Element::Face,
            verts: BTreeSet::new(),
            edges: BTreeSet::new(),
            faces: BTreeSet::new(),
            adjust: None,
        })
    }

    pub fn mesh<'a>(&self, doc: &'a Document) -> Option<&'a Mesh> {
        match &doc.get(self.id)?.shape {
            Some(Shape::Mesh(mesh)) if doc.get(self.id)?.modifiers.is_empty() => Some(mesh),
            _ => None,
        }
    }

    /// Drops indices that no longer exist, for example after undo.
    pub fn clamp(&mut self, mesh: &Mesh) {
        let count = mesh.positions.len() as u32;
        self.verts.retain(|&v| v < count);
        self.edges.retain(|&(a, b)| a < count && b < count);
        self.faces.retain(|&f| f < mesh.faces.len());
    }

    pub fn clear(&mut self) {
        self.verts.clear();
        self.edges.clear();
        self.faces.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.verts.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }

    pub fn set_element(&mut self, element: Element, mesh: &Mesh) {
        // Keep what the old selection touches.
        let verts = self.touched(mesh);
        self.clear();
        self.element = element;
        match element {
            Element::Vertex => self.verts = verts.into_iter().collect(),
            Element::Edge => {
                self.edges.extend(unique_edges(mesh).iter().filter(|(a, b)| verts.contains(a) && verts.contains(b)));
            }
            Element::Face => {
                let inside = |f: &usize| mesh.faces[*f].verts.iter().all(|v| verts.contains(v));
                self.faces = (0..mesh.faces.len()).filter(inside).collect();
            }
        }
    }

    pub fn pick(&mut self, picked: Option<Picked>, extend: bool) {
        if !extend {
            self.clear();
        }
        fn toggle<T: Ord>(set: &mut BTreeSet<T>, value: T) {
            if !set.remove(&value) {
                set.insert(value);
            }
        }
        match picked {
            Some(Picked::Vertex(v)) => toggle(&mut self.verts, v),
            Some(Picked::Edge(e)) => toggle(&mut self.edges, e),
            Some(Picked::Face(f)) => toggle(&mut self.faces, f),
            None => {}
        }
    }

    pub fn select_all(&mut self, mesh: &Mesh) {
        self.clear();
        match self.element {
            Element::Vertex => self.verts = (0..mesh.positions.len() as u32).collect(),
            Element::Edge => self.edges = unique_edges(mesh).into_iter().collect(),
            Element::Face => self.faces = (0..mesh.faces.len()).collect(),
        }
    }

    /// Vertices of all selected elements, sorted.
    pub fn touched(&self, mesh: &Mesh) -> Vec<u32> {
        let mut out: BTreeSet<u32> = self.verts.clone();
        out.extend(self.edges.iter().flat_map(|&(a, b)| [a, b]));
        out.extend(self.faces.iter().flat_map(|&f| mesh.faces[f].verts.iter().copied()));
        out.into_iter().collect()
    }

    /// World-space middle of the selection.
    pub fn center(&self, doc: &Document) -> Option<Vec3> {
        let mesh = self.mesh(doc)?;
        let verts = self.touched(mesh);
        let center = polyonga_core::geometry::edit::center_of(mesh, &verts);
        (!verts.is_empty()).then(|| doc.world_matrix(self.id).transform_point3(center))
    }

    /// Runs an operation and selects its result.
    pub fn run(&mut self, session: &mut Session, op: MeshOp) -> Result<(), String> {
        let start = Arc::new(self.mesh(session.doc()).ok_or("the object has to be turned into a mesh first")?.clone());
        let (faces, verts) = session.edit(|doc| doc.edit_mesh(self.id, &op))?;
        self.clear();
        self.faces = faces.into_iter().collect();
        if self.element == Element::Vertex {
            self.verts = verts.into_iter().collect();
        }
        let mut adjust = Adjust { start, op, revision: session.revision() };
        self.adjust = adjust.value().is_some().then_some(adjust);
        Ok(())
    }

    /// Repeats the last operation with a changed amount, as part of the same undo step.
    pub fn readjust(&mut self, session: &mut Session) -> Result<(), String> {
        let Some(adjust) = &mut self.adjust else { return Ok(()) };
        let result = adjust.op.apply(&adjust.start)?;
        session.amend(|doc| {
            doc.get_mut(self.id)?.shape = Some(Shape::Mesh(result.mesh));
            Ok(())
        })?;
        adjust.revision = session.revision();
        Ok(())
    }

    pub fn end_stale_adjust(&mut self, session: &Session) {
        if self.adjust.as_ref().is_some_and(|a| a.revision != session.revision()) {
            self.adjust = None;
        }
    }
}

/// Moves the vertices of `start` by a world-space matrix.
pub fn transform_verts(start: &Mesh, verts: &[u32], object: Mat4, change: Mat4) -> Mesh {
    let local = object.inverse() * change * object;
    let mut mesh = start.clone();
    for &v in verts {
        let p = &mut mesh.positions[v as usize];
        *p = local.transform_point3(*p);
    }
    mesh
}
