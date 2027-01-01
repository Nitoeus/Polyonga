//! Editing single vertices, edges and faces of an object.

mod adjust;
mod choosing;
mod knife;
mod measured_cut;

pub use adjust::{Adjust, first_slide};
pub use choosing::Choice;
pub use knife::Knife;
pub use measured_cut::{Extent, MAX_CUTS, MeasuredCut};

use glam::{Mat4, Vec3};
use polyonga_core::geometry::edit::{center_of, weights};
use polyonga_core::geometry::topology::unique_edges;
use polyonga_core::geometry::{Axis, Mesh, MeshOp, Plane, Shape};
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

pub struct MeshEdit {
    pub id: ObjectId,
    pub element: Element,
    pub verts: BTreeSet<u32>,
    pub edges: BTreeSet<(u32, u32)>,
    pub faces: BTreeSet<usize>,
    pub adjust: Option<Adjust>,
    pub knife: Option<Knife>,
    pub cut: Option<MeasuredCut>,
    /// Moves nearby vertices along with the selected ones.
    pub is_soft: bool,
    pub radius: f32,
    /// Mirror that changes on one side are repeated across.
    pub symmetry: Option<Plane>,
    shown: Option<(WeightKey, Vec<(u32, f32)>)>,
    /// Counterparts of the vertices, for drawing.
    twins: Option<(Plane, Vec<Option<u32>>)>,
    /// Revision that the remembered values belong to.
    seen: u64,
}

/// Selected vertices, radius and size of the mesh.
type WeightKey = (Vec<u32>, f32, usize);

impl MeshEdit {
    /// Makes the points of a shape editable and starts editing them.
    pub fn start(session: &mut Session, id: ObjectId) -> Result<Self, String> {
        session.edit(|doc| doc.begin_mesh_edit(id))?;
        session.selection = vec![id];
        Ok(Self {
            id,
            element: Element::Face,
            verts: BTreeSet::new(),
            edges: BTreeSet::new(),
            faces: BTreeSet::new(),
            adjust: None,
            knife: None,
            cut: None,
            is_soft: false,
            radius: 0.5,
            symmetry: None,
            shown: None,
            twins: None,
            seen: session.revision(),
        })
    }

    pub fn mesh<'a>(&self, doc: &'a Document) -> Option<&'a Mesh> {
        match &doc.get(self.id)?.shape {
            Some(Shape::Mesh(mesh)) => Some(mesh),
            _ => None,
        }
    }

    /// Where the edited mesh is in the world: at the first copy that the modifiers make.
    pub fn world(&self, doc: &Document) -> Mat4 {
        let offset = doc.get(self.id).map_or(Vec3::ZERO, |o| o.mesh_offset());
        doc.world_matrix(self.id) * Mat4::from_translation(offset)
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

    /// A cut has been started, and clicks belong to it.
    pub fn is_cutting(&self) -> bool {
        self.knife.is_some() || self.cut.is_some()
    }

    pub fn is_cut_ready(&self) -> bool {
        self.cut.is_some() || self.knife.as_ref().is_some_and(Knife::is_ready)
    }

    pub fn has(&self, picked: Picked) -> bool {
        match picked {
            Picked::Vertex(v) => self.verts.contains(&v),
            Picked::Edge(e) => self.edges.contains(&e),
            Picked::Face(f) => self.faces.contains(&f),
        }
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
        let center = center_of(mesh, &verts);
        (!verts.is_empty()).then(|| self.world(doc).transform_point3(center))
    }

    /// Weight of every vertex that moves with the selection. Without the soft selection
    /// that are the selected ones.
    pub fn weights(&self, mesh: &Mesh) -> Vec<(u32, f32)> {
        weights(mesh, &self.touched(mesh), self.reach())
    }

    /// Radius of the soft selection, zero when it is off.
    pub fn reach(&self) -> f32 {
        if self.is_soft { self.radius } else { 0.0 }
    }

    /// Like [`Self::weights`], for drawing: only computed again for another selection.
    pub fn shown_weights(&mut self, mesh: &Mesh) -> &[(u32, f32)] {
        let key = (self.touched(mesh), self.radius, mesh.positions.len());
        if self.shown.as_ref().is_none_or(|(known, _)| *known != key) {
            self.shown = Some((key, self.weights(mesh)));
        }
        self.shown.as_ref().map_or(&[], |(_, weights)| weights)
    }

    /// Switches to the mirror across an axis, or off.
    pub fn set_symmetry(&mut self, axis: Option<Axis>, mesh: &Mesh) {
        self.symmetry = axis.map(|axis| Plane::best(mesh, axis));
    }

    /// Counterpart of every vertex across the mirror; empty without symmetry. A drag moves
    /// both sides alike, so it does not have to look again.
    pub fn twins(&mut self, mesh: &Mesh) -> &[Option<u32>] {
        let Some(plane) = self.symmetry else { return &[] };
        if self.twins.as_ref().is_none_or(|(known, twins)| *known != plane || twins.len() != mesh.positions.len()) {
            self.twins = Some((plane, plane.twins(mesh)));
        }
        self.twins.as_ref().map_or(&[], |(_, twins)| twins)
    }

    /// The model was changed, so distances are not the same any more.
    pub fn forget_weights(&mut self) {
        self.shown = None;
        self.twins = None;
    }

    /// Runs an operation and selects its result.
    pub fn run(&mut self, session: &mut Session, op: MeshOp) -> Result<(), String> {
        let start = Arc::new(self.mesh(session.doc()).ok_or("the object has to be turned into a mesh first")?.clone());
        let before = session.doc().clone();
        let result = session.edit(|doc| doc.edit_mesh_symmetric(self.id, &op, self.symmetry))?;
        self.clear();
        self.forget_weights();
        match self.element {
            Element::Vertex => self.verts = result.verts.into_iter().collect(),
            Element::Edge => self.edges = result.edges.into_iter().collect(),
            Element::Face => self.faces = result.faces.into_iter().collect(),
        }
        self.adjust = Adjust::new(before, start, op, self.symmetry, session.revision());
        Ok(())
    }

    /// Repeats the last operation with a changed amount, as part of the same undo step.
    pub fn readjust(&mut self, session: &mut Session) -> Result<(), String> {
        let Some(adjust) = &mut self.adjust else { return Ok(()) };
        let mesh = adjust.apply()?;
        // Shape keys follow from the mesh before the operation, not from its last result.
        session.remake(&adjust.before, |doc| {
            doc.get_mut(self.id)?.shape = Some(Shape::Mesh(mesh.into()));
            Ok(())
        })?;
        adjust.revision = session.revision();
        Ok(())
    }

    /// Any other change ends what refers to the mesh as it was.
    pub fn end_stale(&mut self, session: &Session) {
        if self.seen != session.revision() && !session.is_in_gesture() {
            self.forget_weights();
            self.seen = session.revision();
        }
        if self.adjust.as_ref().is_some_and(|a| a.revision != session.revision()) {
            self.adjust = None;
        }
        if self.knife.as_ref().is_some_and(|k| k.revision != session.revision()) {
            self.knife = None;
        }
        if self.cut.as_ref().is_some_and(|c| c.revision != session.revision()) {
            self.cut = None;
        }
    }
}

/// Moves the vertices of `start` by a local matrix, each as far as its weight says.
pub fn transform_verts(start: &Mesh, verts: &[(u32, f32)], change: Mat4) -> Mesh {
    let mut mesh = start.clone();
    for &(v, weight) in verts {
        let p = &mut mesh.positions[v as usize];
        *p = p.lerp(change.transform_point3(*p), weight);
    }
    mesh
}
