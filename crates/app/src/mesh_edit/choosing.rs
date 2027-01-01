//! Changing the selection of points, edges and faces by what is around it or like it.

use super::{Element, MeshEdit};
use polyonga_core::geometry::edit::{Likeness, Reach};
use polyonga_core::geometry::topology::unique_edges;
use polyonga_core::{Document, Object};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Reach(Reach),
    Like(Likeness),
    /// Faces with the same color.
    Color,
}

impl MeshEdit {
    pub fn choose(&mut self, doc: &Document, choice: Choice) {
        let Some((object, mesh)) = doc.get(self.id).zip(self.mesh(doc)) else { return };
        match (choice, self.element) {
            (Choice::Reach(reach), Element::Vertex) => self.verts = reach.verts(mesh, &self.verts),
            (Choice::Reach(reach), Element::Edge) => self.edges = reach.edges(mesh, &unique_edges(mesh), &self.edges),
            (Choice::Reach(reach), Element::Face) => self.faces = reach.faces(mesh, &self.faces),
            (Choice::Like(likeness), _) => self.faces = likeness.faces(mesh, &self.faces),
            (Choice::Color, _) => {
                let color = |object: &Object, f: usize| object.swatch(mesh.faces[f].slot);
                let wanted: BTreeSet<u16> = self.faces.iter().map(|&f| color(object, f)).collect();
                self.faces = (0..mesh.faces.len()).filter(|&f| wanted.contains(&color(object, f))).collect();
            }
        }
        // The arrow belongs to what was selected before.
        self.adjust = None;
    }
}
