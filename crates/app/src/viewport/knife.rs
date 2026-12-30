//! Drawing a cut over the model.

use super::View;
use super::mesh_input::{is_visible, part_of_line, pick};
use crate::editor::Editor;
use crate::mesh_edit::{Element, Picked};
use crate::theme::Theme;
use eframe::egui::{Painter, Pos2, Stroke};
use glam::Vec3;
use polyonga_core::geometry::CutPoint;
use polyonga_core::{Instance, Session};

fn world(instance: &Instance, point: &CutPoint) -> Vec3 {
    instance.world.transform_point3(point.position(&instance.mesh.mesh))
}

/// Place under the pointer: a vertex if one is close, then an edge, then the face.
fn place(view: &View, pos: Pos2, instance: &Instance) -> Option<CutPoint> {
    let found = [Element::Vertex, Element::Edge, Element::Face].into_iter().find_map(|e| pick(view, pos, e, instance));
    match found? {
        Picked::Vertex(vert) => Some(CutPoint::Vert { vert }),
        Picked::Edge(edge) => Some(CutPoint::Edge { edge, at: along(view, pos, edge, instance) }),
        Picked::Face(face) => {
            let hit = polyonga_render::pick::pick_instance(&view.ray(pos), instance)?;
            Some(CutPoint::Face { face, position: instance.world.inverse().transform_point3(hit.point) })
        }
    }
}

/// Part of an edge that lies before the point under the pointer.
fn along(view: &View, pos: Pos2, (a, b): (u32, u32), instance: &Instance) -> f32 {
    let [from, to] = [a, b].map(|vert| world(instance, &CutPoint::Vert { vert }));
    part_of_line(view, pos, from, to)
}

/// Everything that a straight line on the screen crosses between two places, and its end.
fn crossings(view: &View, from: &CutPoint, to: CutPoint, instance: &Instance) -> Vec<CutPoint> {
    let mesh = &instance.mesh.mesh;
    let (Some(start), Some(end)) = (view.project(world(instance, from)), view.project(world(instance, &to))) else {
        return vec![to];
    };
    let touches = |point: &CutPoint, (a, b): (u32, u32)| match *point {
        CutPoint::Vert { vert } => vert == a || vert == b,
        CutPoint::Edge { edge, .. } => edge == (a, b),
        CutPoint::Face { .. } => false,
    };
    let screen: Vec<Option<Pos2>> =
        mesh.positions.iter().map(|&p| view.project(instance.world.transform_point3(p))).collect();
    let line = end - start;
    let mut found: Vec<(f32, CutPoint)> = Vec::new();
    for &edge in instance.mesh.edges() {
        if touches(from, edge) || touches(&to, edge) {
            continue;
        }
        let (Some(a), Some(b)) = (screen[edge.0 as usize], screen[edge.1 as usize]) else { continue };
        let side = b - a;
        let det = line.x * side.y - line.y * side.x;
        if det.abs() < 1e-6 {
            continue;
        }
        let offset = a - start;
        let s = (offset.x * side.y - offset.y * side.x) / det;
        let t = (offset.x * line.y - offset.y * line.x) / det;
        if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&t) {
            continue;
        }
        let pos = start + line * s;
        let at = along(view, pos, edge, instance);
        // Close to a corner the cut runs through it, which saves needle-thin faces.
        let point = if pos.distance(a) < 3.0 {
            CutPoint::Vert { vert: edge.0 }
        } else if pos.distance(b) < 3.0 {
            CutPoint::Vert { vert: edge.1 }
        } else {
            CutPoint::Edge { edge, at }
        };
        if [from, &to].contains(&&point) || found.iter().any(|(_, p)| *p == point) {
            continue;
        }
        if is_visible(view, instance, pos, world(instance, &point)) {
            found.push((s, point));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|f| f.1).chain([to]).collect()
}

pub fn click(view: &View, pos: Pos2, ed: &mut Editor, session: &Session) {
    let Some(instance) = ed.cage(session) else { return };
    let Some(knife) = ed.mesh_edit.as_mut().and_then(|e| e.knife.as_mut()) else { return };
    let Some(place) = place(view, pos, &instance) else { return };
    let points = match knife.points.last() {
        Some(last) if *last == place => return,
        Some(last) => crossings(view, last, place, &instance),
        None => vec![place],
    };
    knife.add(points);
}

pub fn paint(painter: &Painter, view: &View, pointer: Option<Pos2>, ed: &mut Editor, session: &Session, theme: &Theme) {
    if ed.mesh_edit.as_ref().is_none_or(|e| e.knife.is_none()) {
        return;
    }
    let Some(instance) = ed.cage(session) else { return };
    let Some(knife) = ed.mesh_edit.as_ref().and_then(|e| e.knife.as_ref()) else { return };
    let mut line: Vec<Pos2> = knife.points.iter().filter_map(|p| view.project(world(&instance, p))).collect();
    line.iter().for_each(|&p| {
        painter.circle_filled(p, 4.0, theme.selected);
    });
    let next = pointer.and_then(|pos| place(view, pos, &instance)).and_then(|p| view.project(world(&instance, &p)));
    if let Some(next) = next {
        painter.circle_filled(next, 4.5, eframe::egui::Color32::WHITE);
        line.push(next);
    }
    painter.line(line, Stroke::new(2.0, theme.selected));
}
