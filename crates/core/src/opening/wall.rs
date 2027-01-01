//! The side of a shape that a hole goes into.

use crate::Instance;
use glam::{Vec2, Vec3};
use polyonga_geometry::topology::{EdgeMap, open_edge_count};
use std::sync::Arc;

/// Distance from the surface at which rays start.
const CLEAR: f32 = 1e-3;
/// Faces belong to one flat side up to this cosine between them.
const FLAT: f32 = 0.9995;
/// Faces of a round side that still look the same way.
const ROUND: f32 = 0.75;

/// A side of a shape, seen from outside. Its coordinates are distances from the origin of the
/// world to the right, up and toward the viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub right: Vec3,
    pub up: Vec3,
    pub normal: Vec3,
    pub min: Vec2,
    pub max: Vec2,
    /// Where the surface is along the normal.
    pub level: f32,
    /// The part that sticks out farthest; more than `level` on round shapes.
    pub front: f32,
    is_flat: bool,
}

impl Wall {
    pub fn at(&self, place: Vec2, along: f32) -> Vec3 {
        self.right * place.x + self.up * place.y + self.normal * along
    }

    pub fn room(&self) -> Vec2 {
        self.max - self.min
    }

    /// Whether it has a bottom, unlike floors and ceilings.
    pub fn is_upright(&self) -> bool {
        self.normal.y.abs() < 0.7
    }

    fn place(&self, point: Vec3) -> Vec2 {
        Vec2::new(point.dot(self.right), point.dot(self.up))
    }
}

/// A shape that can get holes, prepared for many questions about it.
pub struct Surface {
    pub(super) instance: Instance,
    map: EdgeMap,
    /// Holes in such a shape may look broken, because it has no inside.
    pub is_open: bool,
}

impl Surface {
    pub fn new(instance: &Instance) -> Self {
        let mesh = &instance.mesh.mesh;
        Self { instance: instance.clone(), map: EdgeMap::new(mesh), is_open: open_edge_count(mesh) > 0 }
    }

    pub fn is_of(&self, instance: &Instance) -> bool {
        let known = &self.instance;
        known.id == instance.id && known.world == instance.world && Arc::ptr_eq(&known.mesh, &instance.mesh)
    }

    /// The side around a point on a face. Round shapes give what looks the same way, unless
    /// the hole fits on one of their faces.
    pub(super) fn wall(&self, face: usize, point: Vec3, size: Vec2) -> Wall {
        let normal = self.normal(face);
        let up = if normal.y.abs() > 0.99 {
            Vec3::NEG_Z * normal.y.signum()
        } else {
            (Vec3::Y - normal * normal.y).normalize()
        };
        let level = point.dot(normal);
        let start = Wall {
            right: up.cross(normal),
            up,
            normal,
            min: Vec2::INFINITY,
            max: Vec2::NEG_INFINITY,
            level,
            front: level,
            is_flat: true,
        };
        let flat = self.grow(start, face, |f| {
            let is_level = |p: Vec3| (p.dot(normal) - level).abs() < 2e-3 * level.abs().max(1.0);
            self.normal(f).dot(normal) > FLAT && self.corners(f).all(is_level)
        });
        if flat.room().cmpgt(size).all() {
            return flat;
        }
        let round = self.grow(start, face, |f| self.normal(f).dot(normal) > ROUND);
        if round.room() == flat.room() { flat } else { Wall { is_flat: false, ..round } }
    }

    /// Takes in all wanted faces that are connected to the first one.
    fn grow(&self, mut wall: Wall, face: usize, wanted: impl Fn(usize) -> bool) -> Wall {
        let faces = &self.instance.mesh.mesh.faces;
        let mut is_known = vec![false; faces.len()];
        is_known[face] = true;
        let mut open = vec![face];
        while let Some(face) = open.pop() {
            for corner in self.corners(face) {
                let place = wall.place(corner);
                (wall.min, wall.max) = (wall.min.min(place), wall.max.max(place));
                wall.front = wall.front.max(corner.dot(wall.normal));
            }
            for (a, b) in faces[face].edges() {
                if let Some(next) = self.map.twin(a, b).filter(|&n| !is_known[n]) {
                    is_known[next] = true;
                    if wanted(next) {
                        open.push(next);
                    }
                }
            }
        }
        wall
    }

    /// How far it is to the other side behind a place of this size, but not farther than the
    /// next room.
    pub(super) fn thickness(&self, wall: &Wall, center: Vec2, size: Vec2) -> f32 {
        let start = wall.front + CLEAR;
        // Beside a round shape or in an older hole there is nothing to go through.
        let reach = if wall.is_flat { CLEAR * 3.0 } else { size.max_element() };
        let through = |offset: Vec2| {
            let from = wall.at(center + offset * size * 0.49, start);
            let enter = self.hit(from, -wall.normal, false)?;
            let inside = enter + CLEAR * 0.1;
            let leave = self.hit(from - wall.normal * inside, -wall.normal, true)?;
            (start - enter > wall.level - reach).then_some(inside + leave - (start - wall.level))
        };
        let samples = [Vec2::ZERO, Vec2::ONE, Vec2::NEG_ONE, Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0)];
        samples.into_iter().filter_map(through).reduce(f32::max).unwrap_or_else(|| {
            let mesh = &self.instance.mesh.mesh;
            let along = |p: &Vec3| self.instance.world.transform_point3(*p).dot(wall.normal);
            wall.level - mesh.positions.iter().map(along).fold(wall.level, f32::min)
        })
    }

    /// Distance to the next place where a ray gets out of the shape, or into it.
    fn hit(&self, from: Vec3, dir: Vec3, leaves: bool) -> Option<f32> {
        let to_local = self.instance.world.inverse();
        let (origin, dir) = (to_local.transform_point3(from), to_local.transform_vector3(dir));
        let mesh = &self.instance.mesh;
        let wanted = |f: usize| (mesh.mesh.face_normal(f).dot(dir) > 0.0) == leaves;
        mesh.tree().hit_if(origin, dir, wanted).map(|(distance, _)| distance)
    }

    fn normal(&self, face: usize) -> Vec3 {
        let normal = self.instance.mesh.mesh.face_normal(face);
        self.instance.world.inverse().transpose().transform_vector3(normal).normalize_or(Vec3::Y)
    }

    fn corners(&self, face: usize) -> impl Iterator<Item = Vec3> + '_ {
        let mesh = &self.instance.mesh.mesh;
        mesh.faces[face].verts.iter().map(|&v| self.instance.world.transform_point3(mesh.positions[v as usize]))
    }
}
