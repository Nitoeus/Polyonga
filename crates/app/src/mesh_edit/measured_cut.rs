//! Straight cuts at measured places, before they are made.

use super::{Element, MeshEdit};
use glam::{Mat4, Vec3};
use polyonga_core::Session;
use polyonga_core::geometry::{Axis, Mesh, MeshOp, Plane};
use std::collections::BTreeSet;

/// Most cuts at once.
pub const MAX_CUTS: u32 = 100;
/// Shortest distance in meters.
const LEAST: f32 = 0.001;

type Lines = Vec<(Vec3, Vec3)>;

pub struct MeasuredCut {
    pub axis: Axis,
    /// Measures from the end with the higher coordinates.
    pub from_end: bool,
    /// Meters up to the first cut, and between two of them.
    pub distance: f32,
    pub count: u32,
    /// Leaves the faces alone that are not selected.
    pub only_selected: bool,
    pub(super) revision: u64,
    /// Lines that the cut would make, for one state of the settings.
    shown: Option<(u64, MeshOp, Option<Plane>, Lines)>,
}

/// Extent of a mesh along an axis: its start and end in the space of the mesh, and the
/// meters of one unit there.
#[derive(Clone, Copy, Debug)]
pub struct Extent {
    pub min: f32,
    pub max: f32,
    pub scale: f32,
}

impl Extent {
    pub fn new(mesh: &Mesh, world: Mat4, axis: Axis) -> Self {
        let bounds = mesh.bounds();
        let scale = world.transform_vector3(Vec3::AXES[axis as usize]).length().max(1e-9);
        Self { min: bounds.min[axis as usize], max: bounds.max[axis as usize], scale }
    }

    pub fn meters(&self) -> f32 {
        ((self.max - self.min) * self.scale).max(0.0)
    }
}

impl MeasuredCut {
    /// Halves the longest side.
    fn new(mesh: &Mesh, world: Mat4, revision: u64) -> Self {
        let meters = |axis: &Axis| Extent::new(mesh, world, *axis).meters();
        // Height first, because most things are divided into floors or layers.
        let longest = [Axis::X, Axis::Z, Axis::Y].into_iter().max_by(|a, b| {
            let (a, b) = (meters(a), meters(b));
            if (a - b).abs() < 1e-3 { std::cmp::Ordering::Equal } else { a.total_cmp(&b) }
        });
        let axis = longest.unwrap_or(Axis::Y);
        let distance = (meters(&axis) * 0.5).max(LEAST);
        Self { axis, from_end: false, distance, count: 1, only_selected: false, revision, shown: None }
    }

    /// Cuts that have room, at least one.
    pub fn most(&self, extent: Extent) -> u32 {
        let fitting = ((extent.meters() - LEAST) / self.distance.max(LEAST)).floor().max(1.0);
        (fitting as u32).min(MAX_CUTS)
    }

    /// Chooses the distance so that all pieces get the same size.
    pub fn divide_evenly(&mut self, extent: Extent) {
        self.distance = (extent.meters() / (self.count + 1) as f32).max(LEAST);
    }

    /// Moves the first cut to a place in the space of the mesh, in whole centimeters.
    pub fn move_to(&mut self, place: Vec3, extent: Extent) {
        let place = place[self.axis as usize];
        let units = if self.from_end { extent.max - place } else { place - extent.min };
        let most = (extent.meters() - LEAST).max(LEAST);
        self.distance = ((units * extent.scale * 100.0).round() / 100.0).clamp(LEAST, most);
        self.count = self.count.min(self.most(extent));
    }

    /// Coordinates of the cuts in the space of the mesh.
    pub fn places(&self, extent: Extent) -> Vec<f32> {
        let step = self.distance.max(LEAST) / extent.scale;
        let place = |i: u32| {
            let way = step * i as f32;
            if self.from_end { extent.max - way } else { extent.min + way }
        };
        (1..=self.count.min(self.most(extent))).map(place).collect()
    }

    fn op(&self, extent: Extent, selected: &BTreeSet<usize>) -> MeshOp {
        let faces = if self.only_selected { selected.iter().copied().collect() } else { Vec::new() };
        MeshOp::PlaneCut { axis: self.axis, at: self.places(extent), faces }
    }
}

impl MeshEdit {
    pub fn toggle_cut(&mut self, session: &Session) {
        let doc = session.doc();
        let new = self.mesh(doc).map(|mesh| MeasuredCut::new(mesh, self.world(doc), session.revision()));
        self.cut = if self.cut.is_some() { None } else { new };
        (self.knife, self.adjust) = (None, None);
    }

    pub fn finish_cut(&mut self, session: &mut Session) -> Result<(), String> {
        let doc = session.doc();
        let Some((mesh, cut)) = self.mesh(doc).zip(self.cut.as_ref()) else { return Ok(()) };
        let op = cut.op(Extent::new(mesh, self.world(doc), cut.axis), &self.faces);
        // The new edges are selected, so they can be moved at once.
        let before = std::mem::replace(&mut self.element, Element::Edge);
        let result = self.run(session, op);
        if result.is_ok() {
            self.cut = None;
        } else {
            self.element = before;
        }
        result
    }

    /// Lines that the measured cut would make on the mesh, in its space.
    pub fn cut_lines(&mut self, session: &Session) -> &[(Vec3, Vec3)] {
        let doc = session.doc();
        let world = self.world(doc);
        let Some((mesh, cut)) = self.mesh(doc).zip(self.cut.as_ref()) else { return &[] };
        let op = cut.op(Extent::new(mesh, world, cut.axis), &self.faces);
        let (revision, plane) = (session.revision(), self.symmetry);
        let is_known = |s: &(u64, MeshOp, Option<Plane>, Lines)| s.0 == revision && s.1 == op && s.2 == plane;
        if !cut.shown.as_ref().is_some_and(is_known) {
            // Settings that cut nothing show nothing; the button explains why.
            let lines = op.apply_symmetric(mesh, plane).map_or(Vec::new(), |result| {
                let at = |v: u32| result.mesh.positions[v as usize];
                result.edges.iter().map(|&(a, b)| (at(a), at(b))).collect()
            });
            if let Some(cut) = &mut self.cut {
                cut.shown = Some((revision, op, plane, lines));
            }
        }
        self.cut.as_ref().and_then(|c| c.shown.as_ref()).map_or(&[], |s| &s.3)
    }
}
