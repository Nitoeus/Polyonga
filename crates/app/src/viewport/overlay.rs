//! Outlines of selected and hovered things.

use super::input::ViewInput;
use super::outline::EdgeCache;
use super::{View, measured_cut, mesh_input, mirror, painting, rigging, sculpting};
use crate::editor::{Editor, Tool};
use crate::mesh_edit::{Element, Picked};
use crate::theme::line_color;
use eframe::egui::{Color32, Shape, Stroke};
use glam::Vec3;
use polyonga_core::geometry::check::Report;
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::{Instance, Session};
use polyonga_render::Line;

/// Marking more faces than this would slow down the view.
const MAX_MARKED: usize = 2000;

/// Selected objects with more edges than this together only show their boxes.
const MAX_EDGES: usize = 100_000;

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

    /// Quick enough for thousands of objects, so it is only shown where nothing covers it.
    fn frame(&mut self, instance: &Instance, color: Color32) {
        let (corners, color) = (instance.bounds().corners(), line_color(color, 1.0));
        for i in 0..8usize {
            let next = [1, 2, 4].into_iter().filter(|bit| i & bit == 0).map(|bit| i | bit);
            self.lines.extend(next.map(|next| Line { a: corners[i], b: corners[next], color, width: 1.4 }));
        }
    }

    fn problems(&mut self, view: &View, instance: &Instance, report: &Report, color: Color32) {
        let at = |v: u32| instance.world.transform_point3(instance.mesh.mesh.positions[v as usize]);
        let edges = report.open_edges.iter().chain(&report.crowded_edges);
        let line = |&(a, b): &(u32, u32)| Line { a: at(a), b: at(b), color: line_color(color, 1.0), width: 4.0 };
        self.lines_on_top.extend(edges.map(line));
        let faces: Vec<usize> = report.flipped_faces.iter().chain(&report.degenerate_faces).copied().collect();
        for &face in faces.iter().take(MAX_MARKED) {
            self.fill_face(view, instance, face, color.gamma_multiply(0.45));
            // Triangles without area have nothing to fill.
            let edges = instance.mesh.mesh.faces[face].edges();
            self.lines_on_top.extend(edges.map(|(a, b)| Line { width: 2.0, ..line(&(a, b)) }));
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
    cache.tidy();
    if let Some(sculpt) = &ed.sculpt {
        sculpting::build(&mut out, sculpt, &ed.theme());
        return out;
    }
    if let Some(painting) = &ed.painting {
        painting::build(&mut out, painting, &ed.theme());
        return out;
    }
    if ed.is_weighting() {
        rigging::show_brush(&mut out, ed, session);
        return out;
    }
    if ed.mesh_edit.is_some() {
        edit_mode(&mut out, ed, session, view, input);
        measured_cut::build(&mut out, ed, session);
        return out;
    }
    let theme = ed.theme();
    if let Some(hovered) = input.hovered.filter(|h| !session.selection.contains(h)) {
        let ids = session.doc().subtrees(&[hovered]);
        let hovered: Vec<Instance> =
            ed.scene(session).iter().filter(|i| ids.contains(&i.id) && !i.is_operand).cloned().collect();
        for instance in &hovered {
            let edges = cache.get(instance, &view.camera);
            out.outline(instance, &edges, theme.weak, 1.4);
        }
    }
    let only = if ed.workspace.has_bones() { rigging::outlined(ed, session) } else { None };
    // The bones show which model it is.
    let is_shown = |i: &Instance| only.as_ref().is_none_or(|only| only.contains(&i.id));
    let selected = ed.selected_instances(session);
    let selected: Vec<&Instance> = selected.iter().filter(|i| is_shown(i)).collect();
    let (mut edges, mut count) = (Vec::new(), 0);
    let is_too_much = |count: usize| count > MAX_EDGES && selected.len() > 1;
    for instance in &selected {
        if is_too_much(count) {
            break;
        }
        edges.push(cache.get(instance, &view.camera));
        count += edges.last().map_or(0, Vec::len);
    }
    if is_too_much(count) {
        edges.clear();
    }
    for (i, &instance) in selected.iter().enumerate() {
        let color = if instance.is_operand { theme.danger } else { theme.selected };
        match edges.get(i) {
            Some(edges) => out.outline(instance, edges, color, 2.0),
            None => out.frame(instance, color),
        }
        if let Some(report) = ed.check.marked(&instance.mesh) {
            out.problems(view, instance, &report, theme.danger);
        }
    }
    out
}

fn edit_mode(out: &mut Overlay, ed: &mut Editor, session: &Session, view: &View, input: &ViewInput) {
    let theme = ed.theme();
    let hovered = input
        .free_pointer()
        .filter(|_| ed.tool != Tool::Measure)
        .and_then(|pos| mesh_input::hovered(view, pos, ed, session));
    let Some(instance) = ed.cage(session) else { return };
    let Some(edit) = &mut ed.mesh_edit else { return };
    let element = edit.element;
    let (verts, edges, faces) = (edit.verts.clone(), edit.edges.clone(), edit.faces.clone());
    let mesh = &instance.mesh.mesh;
    let at = |v: u32| -> Vec3 { instance.world.transform_point3(mesh.positions[v as usize]) };
    let line =
        |a: u32, b: u32, color: Color32, width: f32| Line { a: at(a), b: at(b), color: line_color(color, 1.0), width };
    let base = if theme.dark { Color32::from_gray(20) } else { Color32::from_gray(40) };
    out.lines.extend(instance.mesh.edges().iter().map(|&(a, b)| line(a, b, base, 1.2)));
    if element == Element::Vertex {
        out.lines.extend((0..mesh.positions.len() as u32).map(|v| line(v, v, base, 6.0)));
    }
    out.lines.extend(mesh.sharp.iter().map(|&(a, b)| line(a, b, theme.accent, 3.0)));
    mirror::build(out, edit, &instance, view, &theme);
    if edit.is_soft {
        let partly = edit.shown_weights(mesh).iter().filter(|(_, weight)| *weight < 1.0);
        out.lines_on_top.extend(partly.map(|&(v, w)| line(v, v, theme.selected.gamma_multiply(0.25 + w * 0.6), 6.5)));
        if let Some(center) = edit.center(session.doc()).filter(|_| !edit.is_empty()) {
            let world = instance.world.transform_vector3(Vec3::X * edit.radius).length();
            if let Some(at) = view.project(center) {
                let stroke = Stroke::new(1.4, theme.accent.gamma_multiply(0.7));
                out.shapes.push(Shape::circle_stroke(at, world / view.unit(center), stroke));
            }
        }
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
