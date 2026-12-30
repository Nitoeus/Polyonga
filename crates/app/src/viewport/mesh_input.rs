//! Picking vertices, edges and faces.

use super::View;
use super::gizmo::segment_distance;
use crate::editor::Editor;
use crate::mesh_edit::{Element, Picked};
use eframe::egui::{Pos2, Rect};
use glam::Vec3;
use polyonga_core::{Instance, Session};
use polyonga_render::pick::pick_instance;

const REACH: f32 = 12.0;

/// False when the mesh itself covers the point.
pub fn is_visible(view: &View, instance: &Instance, screen: Pos2, point: Vec3) -> bool {
    let ray = view.ray(screen);
    let distance = (point - ray.origin).dot(ray.dir);
    let tolerance = view.unit(point) * 4.0;
    pick_instance(&ray, instance).is_none_or(|hit| hit.distance > distance - tolerance)
}

/// Part of a line that lies before the place seen at a screen position. The same part of
/// the line on the screen would be wrong, because near things look larger.
pub fn part_of_line(view: &View, screen: Pos2, from: Vec3, to: Vec3) -> f32 {
    let line = to - from;
    let distance = view.ray(screen).closest_on_line(from, line.normalize_or_zero()).unwrap_or(0.0);
    (distance / line.length().max(1e-9)).clamp(0.0, 1.0)
}

pub fn pick(view: &View, pos: Pos2, element: Element, instance: &Instance) -> Option<Picked> {
    let mesh = &instance.mesh.mesh;
    let world = |v: u32| instance.world.transform_point3(mesh.positions[v as usize]);
    match element {
        Element::Face => pick_instance(&view.ray(pos), instance).map(|h| Picked::Face(h.face)),
        Element::Vertex => {
            let candidates = (0..mesh.positions.len() as u32).filter_map(|v| {
                let screen = view.project(world(v))?;
                let distance = screen.distance(pos);
                (distance < REACH && is_visible(view, instance, screen, world(v))).then_some((distance, v))
            });
            candidates.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, v)| Picked::Vertex(v))
        }
        Element::Edge => {
            let candidates = instance.mesh.edges().iter().filter_map(|&(a, b)| {
                let (from, to) = (view.project(world(a))?, view.project(world(b))?);
                let distance = segment_distance(pos, from, to);
                if distance >= REACH {
                    return None;
                }
                let t = ((pos - from).dot(to - from) / (to - from).length_sq().max(1e-6)).clamp(0.0, 1.0);
                let screen = from + (to - from) * t;
                let point = world(a).lerp(world(b), part_of_line(view, screen, world(a), world(b)));
                is_visible(view, instance, screen, point).then_some((distance, (a, b)))
            });
            candidates.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, e)| Picked::Edge(e))
        }
    }
}

pub fn click(view: &View, pos: Pos2, extend: bool, ed: &mut Editor, session: &Session) {
    let Some(instance) = ed.cage(session) else { return };
    if let Some(edit) = &mut ed.mesh_edit {
        let picked = pick(view, pos, edit.element, &instance);
        edit.pick(picked, extend);
        edit.adjust = None;
    }
}

/// Element under the pointer, for highlighting.
pub fn hovered(view: &View, pos: Pos2, ed: &mut Editor, session: &Session) -> Option<Picked> {
    if ed.mesh_edit.as_ref()?.knife.is_some() {
        return None;
    }
    let instance = ed.cage(session)?;
    pick(view, pos, ed.mesh_edit.as_ref()?.element, &instance)
}

/// Selects every element inside the area, also hidden ones.
pub fn select_box(view: &View, area: Rect, extend: bool, ed: &mut Editor, session: &Session) {
    let Some(instance) = ed.cage(session) else { return };
    let Some(edit) = &mut ed.mesh_edit else { return };
    let mesh = &instance.mesh.mesh;
    let inside: Vec<bool> = mesh
        .positions
        .iter()
        .map(|&p| view.project(instance.world.transform_point3(p)).is_some_and(|s| area.contains(s)))
        .collect();
    let has = |v: &u32| inside[*v as usize];
    if !extend {
        edit.clear();
    }
    edit.adjust = None;
    match edit.element {
        Element::Vertex => edit.verts.extend((0..inside.len() as u32).filter(has)),
        Element::Edge => edit.edges.extend(instance.mesh.edges().iter().copied().filter(|(a, b)| has(a) && has(b))),
        Element::Face => {
            edit.faces.extend((0..mesh.faces.len()).filter(|&f| mesh.faces[f].verts.iter().all(has)));
        }
    }
}
