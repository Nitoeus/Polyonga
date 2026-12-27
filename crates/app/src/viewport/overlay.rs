//! Outlines of selected and hovered things.

use super::input::ViewInput;
use super::{View, mesh_input};
use crate::editor::Editor;
use crate::mesh_edit::{Element, Picked};
use crate::theme::line_color;
use eframe::egui::{Color32, Shape, Stroke};
use glam::Vec3;
use polyonga_core::geometry::topology::{feature_edges, unique_edges};
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::{Evaluated, Instance, Session};
use polyonga_render::Line;
use std::collections::HashMap;
use std::sync::Arc;

type Edges = Arc<Vec<(u32, u32)>>;

/// Outline edges of meshes that were highlighted recently.
#[derive(Default)]
pub struct EdgeCache(HashMap<usize, (Arc<Evaluated>, Edges)>);

impl EdgeCache {
    fn get(&mut self, mesh: &Arc<Evaluated>) -> Edges {
        if self.0.len() > 512 {
            self.0.clear();
        }
        let key = Arc::as_ptr(mesh) as usize;
        let entry = self
            .0
            .entry(key)
            .or_insert_with(|| (mesh.clone(), Arc::new(feature_edges(&mesh.mesh, 28f32.to_radians()))));
        entry.1.clone()
    }
}

#[derive(Default)]
pub struct Overlay {
    pub lines: Vec<Line>,
    pub lines_on_top: Vec<Line>,
    /// Painted by egui above the image.
    pub shapes: Vec<Shape>,
}

impl Overlay {
    fn outline(&mut self, instance: &Instance, edges: &[(u32, u32)], color: Color32, width: f32) {
        let at = |v: u32| instance.world.transform_point3(instance.mesh.mesh.positions[v as usize]);
        for &(a, b) in edges {
            let line = |alpha: f32, width: f32| Line { a: at(a), b: at(b), color: line_color(color, alpha), width };
            self.lines.push(line(1.0, width));
            // Faint where something covers it, so the selection never disappears.
            self.lines_on_top.push(line(0.16, width * 0.7));
        }
    }

    fn fill_face(&mut self, view: &View, instance: &Instance, face: usize, color: Color32) {
        let mesh = &instance.mesh.mesh;
        for tri in triangulate(mesh, &mesh.faces[face].verts) {
            let corners = tri.map(|v| view.project(instance.world.transform_point3(mesh.positions[v as usize])));
            if let [Some(a), Some(b), Some(c)] = corners {
                self.shapes.push(Shape::convex_polygon(vec![a, b, c], color, Stroke::NONE));
            }
        }
    }
}

pub fn build(ed: &mut Editor, session: &Session, view: &View, input: &ViewInput, cache: &mut EdgeCache) -> Overlay {
    let mut out = Overlay::default();
    if ed.mesh_edit.is_some() {
        edit_mode(&mut out, ed, session, view, input);
        return out;
    }
    let theme = ed.theme();
    if let Some(hovered) = input.hovered.filter(|h| !session.selection.contains(h)) {
        let ids = session.doc().subtree(hovered);
        let hovered: Vec<Instance> =
            ed.scene(session).iter().filter(|i| ids.contains(&i.id) && !i.is_operand).cloned().collect();
        for instance in &hovered {
            let edges = cache.get(&instance.mesh);
            out.outline(instance, &edges, theme.weak, 1.4);
        }
    }
    for instance in ed.selected_instances(session) {
        let edges = cache.get(&instance.mesh);
        let color = if instance.is_operand { theme.danger } else { theme.selected };
        out.outline(&instance, &edges, color, 2.0);
    }
    out
}

fn edit_mode(out: &mut Overlay, ed: &mut Editor, session: &Session, view: &View, input: &ViewInput) {
    let theme = ed.theme();
    let hovered = input.free_pointer().and_then(|pos| mesh_input::hovered(view, pos, ed, session));
    let Some(edit) = &ed.mesh_edit else { return };
    let (id, element) = (edit.id, edit.element);
    let (verts, edges, faces) = (edit.verts.clone(), edit.edges.clone(), edit.faces.clone());
    let Some(instance) = ed.instance(session, id) else { return };
    let mesh = &instance.mesh.mesh;
    let at = |v: u32| -> Vec3 { instance.world.transform_point3(mesh.positions[v as usize]) };
    let line =
        |a: u32, b: u32, color: Color32, width: f32| Line { a: at(a), b: at(b), color: line_color(color, 1.0), width };
    let base = if theme.dark { Color32::from_gray(20) } else { Color32::from_gray(40) };
    out.lines.extend(unique_edges(mesh).into_iter().map(|(a, b)| line(a, b, base, 1.2)));
    if element == Element::Vertex {
        out.lines.extend((0..mesh.positions.len() as u32).map(|v| line(v, v, base, 6.0)));
    }
    out.lines_on_top.extend(verts.iter().map(|&v| line(v, v, theme.selected, 8.0)));
    out.lines_on_top.extend(edges.iter().map(|&(a, b)| line(a, b, theme.selected, 3.4)));
    let selected_fill = theme.selected.gamma_multiply(0.45);
    faces.iter().for_each(|&f| out.fill_face(view, &instance, f, selected_fill));
    let light = Color32::WHITE;
    match hovered {
        Some(Picked::Vertex(v)) if !verts.contains(&v) => out.lines_on_top.push(line(v, v, light, 8.0)),
        Some(Picked::Edge((a, b))) if !edges.contains(&(a, b)) => out.lines_on_top.push(line(a, b, light, 3.0)),
        Some(Picked::Face(f)) if !faces.contains(&f) => out.fill_face(view, &instance, f, light.gamma_multiply(0.2)),
        _ => {}
    }
}
