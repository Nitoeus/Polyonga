//! Points, edges and surfaces that a dragged thing snaps to.

use super::View;
use super::drag::Start;
use super::gizmo::segment_distance;
use super::measuring::tag;
use super::mesh_input::part_of_line;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::settings::SnapTo;
use crate::theme::Theme;
use eframe::egui::{Painter, Pos2, Stroke, vec2};
use glam::Vec3;
use polyonga_core::geometry::Bounds;
use polyonga_core::{Instance, Session};
use polyonga_render::pick::{Hit, pick_face};

const REACH: f32 = 12.0;
/// In dense meshes many points lie below the pointer; the closest ones are enough.
const MAX_TRIED: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Point,
    Edge,
    Face,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub kind: Kind,
    pub point: Vec3,
    /// Direction of the surface; only for faces.
    normal: Vec3,
}

/// An object that stays where it is.
struct Still {
    instance: Instance,
    /// Vertices that move after all; empty when none does.
    moving: Vec<bool>,
    screen: Vec<Option<Pos2>>,
}

impl Still {
    fn moves(&self, v: u32) -> bool {
        self.moving.get(v as usize).is_some_and(|m| *m)
    }

    fn at(&self, v: u32) -> Vec3 {
        self.instance.world.transform_point3(self.instance.mesh.mesh.positions[v as usize])
    }
}

pub struct Snap {
    still: Vec<Still>,
    /// View that the positions on the screen belong to.
    seen: Option<View>,
    /// The dragged vertices before the drag.
    points: Vec<Vec3>,
    /// The place of the dragged thing that lands on points and edges.
    anchor: Vec3,
}

impl Snap {
    /// Everything visible, with nothing that moves.
    pub fn scene(ed: &mut Editor, session: &Session) -> Self {
        let visible = ed.scene(session).iter().filter(|i| !i.is_operand).cloned();
        let still = visible.map(|instance| Still { instance, moving: Vec::new(), screen: Vec::new() }).collect();
        Self { still, seen: None, points: Vec::new(), anchor: Vec3::ZERO }
    }

    /// Everything that the drag leaves alone. The object is held at `grabbed` or, without
    /// that, at the origin of the handles.
    pub fn new(ed: &mut Editor, session: &Session, start: &Start, view: &View, grabbed: Hold) -> Self {
        let mut out = Self::scene(ed, session);
        match start {
            Start::Objects(objects) => {
                let doc = session.doc();
                let moving = doc.subtrees(&objects.iter().map(|&(id, _)| id).collect::<Vec<_>>());
                out.still.retain(|s| !moving.contains(&s.instance.id));
                let parts = ed.selected_instances(session);
                let world = |i: &Instance| {
                    i.mesh.mesh.positions.iter().map(|&p| i.world.transform_point3(p)).collect::<Vec<_>>()
                };
                out.points = parts.iter().flat_map(world).collect();
            }
            Start::Verts { mesh, verts, world, mirror } => {
                let mut moving = vec![false; mesh.positions.len()];
                for &(v, _) in verts {
                    moving[v as usize] = true;
                    if let Some(twin) = mirror.as_ref().and_then(|(_, twins)| twins[v as usize]) {
                        moving[twin as usize] = true;
                    }
                }
                let selected = verts.iter().filter(|(_, weight)| *weight >= 1.0);
                out.points = selected.map(|&(v, _)| world.transform_point3(mesh.positions[v as usize])).collect();
                if let Some(instance) = ed.cage(session) {
                    out.still.retain(|s| s.instance.id != instance.id);
                    out.still.push(Still { instance, moving, screen: Vec::new() });
                }
            }
        }
        out.anchor = match grabbed {
            Hold::Origin(origin) => origin,
            Hold::Body { from, pos } => {
                let near = |p: &&Vec3| view.project(**p).is_some_and(|s| s.distance(pos) < REACH);
                let distance = |p: &Vec3| p.distance_squared(from);
                let corner = out.points.iter().filter(near).min_by(|a, b| distance(a).total_cmp(&distance(b)));
                let bounds = Bounds::from_points(out.points.iter().copied());
                corner.copied().unwrap_or_else(|| bounds.center().with_y(bounds.min.y))
            }
        };
        out
    }

    /// Movement that brings the dragged thing to a target. It can only go along `ways`,
    /// or anywhere when there are none. `free` is the movement of the pointer, which still
    /// counts along a surface.
    pub fn offset(&self, target: &Target, ways: &[Vec3], free: Vec3) -> Option<Vec3> {
        let along = |v: Vec3| if ways.is_empty() { v } else { ways.iter().map(|w| *w * v.dot(*w)).sum() };
        if target.kind != Kind::Face {
            return Some(along(target.point - self.anchor));
        }
        // The side that faces the surface touches it.
        let way = along(target.normal);
        let slope = way.length();
        let lowest = self.points.iter().map(|p| p.dot(target.normal)).fold(f32::INFINITY, f32::min);
        let missing = target.point.dot(target.normal) - lowest - free.dot(target.normal);
        (slope > 0.3 && lowest.is_finite()).then(|| free + way / slope * (missing / slope))
    }

    /// Closest target below the pointer: a point, then an edge, then a surface.
    pub fn find(&mut self, view: &View, pos: Pos2, to: SnapTo) -> Option<Target> {
        if (to.points || to.edges) && self.seen != Some(*view) {
            self.seen = Some(*view);
            for still in &mut self.still {
                let count = still.instance.mesh.mesh.positions.len() as u32;
                still.screen = (0..count).map(|v| view.project(still.at(v))).collect();
            }
        }
        let point = if to.points { self.point(view, pos) } else { None };
        let edge = || if to.edges { self.edge(view, pos) } else { None };
        let face = || {
            let normal = |hit: Hit| if hit.normal.dot(view.ray(pos).dir) > 0.0 { -hit.normal } else { hit.normal };
            let hit = if to.faces { self.surface(view, pos) } else { None };
            hit.map(|hit| Target { kind: Kind::Face, point: hit.point, normal: normal(hit) })
        };
        point.or_else(edge).or_else(face)
    }

    fn surface(&self, view: &View, pos: Pos2) -> Option<Hit> {
        let ray = view.ray(pos);
        let hits = self.still.iter().filter_map(|still| {
            let faces = &still.instance.mesh.mesh.faces;
            pick_face(&ray, &still.instance, |f| !faces[f].verts.iter().any(|&v| still.moves(v)))
        });
        hits.min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    fn first_visible(&self, view: &View, mut found: Vec<(f32, Pos2, Vec3)>) -> Option<Vec3> {
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let is_visible = |&(_, screen, point): &(f32, Pos2, Vec3)| {
            let ray = view.ray(screen);
            let distance = (point - ray.origin).dot(ray.dir) - view.unit(point) * 4.0;
            self.surface(view, screen).is_none_or(|hit| hit.distance > distance)
        };
        found.into_iter().take(MAX_TRIED).find(is_visible).map(|f| f.2)
    }

    fn point(&self, view: &View, pos: Pos2) -> Option<Target> {
        let mut found = Vec::new();
        for still in &self.still {
            for (v, screen) in still.screen.iter().enumerate() {
                let Some(screen) = screen.filter(|s| s.distance_sq(pos) < REACH * REACH) else { continue };
                if !still.moves(v as u32) {
                    found.push((screen.distance(pos), screen, still.at(v as u32)));
                }
            }
        }
        let point = self.first_visible(view, found)?;
        Some(Target { kind: Kind::Point, point, normal: Vec3::ZERO })
    }

    fn edge(&self, view: &View, pos: Pos2) -> Option<Target> {
        let mut found = Vec::new();
        for still in &self.still {
            for &(a, b) in still.instance.mesh.edges() {
                let (Some(from), Some(to)) = (still.screen[a as usize], still.screen[b as usize]) else { continue };
                let distance = segment_distance(pos, from, to);
                if distance >= REACH || still.moves(a) || still.moves(b) {
                    continue;
                }
                let t = ((pos - from).dot(to - from) / (to - from).length_sq().max(1e-6)).clamp(0.0, 1.0);
                let screen = from + (to - from) * t;
                let (from, to) = (still.at(a), still.at(b));
                found.push((distance, screen, from.lerp(to, part_of_line(view, screen, from, to))));
            }
        }
        let point = self.first_visible(view, found)?;
        Some(Target { kind: Kind::Edge, point, normal: Vec3::ZERO })
    }
}

/// Where a dragged thing is held.
#[derive(Clone, Copy)]
pub enum Hold {
    Origin(Vec3),
    /// At its surface; close to a corner, the corner counts.
    Body {
        from: Vec3,
        pos: Pos2,
    },
}

impl Target {
    pub fn paint(&self, painter: &Painter, view: &View, theme: &Theme, i18n: I18n) {
        let Some(at) = view.project(self.point) else { return };
        painter.circle_stroke(at, 8.0, Stroke::new(2.4, theme.selected));
        let name = match self.kind {
            Kind::Point => "snap.point",
            Kind::Edge => "snap.edge",
            Kind::Face => "snap.face",
        };
        tag(painter, at + vec2(0.0, -24.0), i18n.t(name), theme);
    }
}
