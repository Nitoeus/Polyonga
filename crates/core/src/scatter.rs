//! Spreads linked copies of objects over a surface.

use crate::document::Document;
use crate::eval::{Evaluator, Instance};
use crate::object::{Object, ObjectId};
use glam::{Mat4, Quat, Vec3};
use polyonga_geometry::triangulate::triangulate;
use std::collections::HashMap;
use std::sync::Arc;

/// Most copies at once.
pub const MOST_COPIES: usize = 500;
/// Most objects that all copies together can have.
pub(crate) const MOST_OBJECTS: usize = 10_000;
/// Random places that are tried for every copy; the one with the most room wins.
const TRIES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scatter {
    pub count: usize,
    /// How much smaller or larger copies can be, as a part of their size.
    pub variation: f32,
    /// Turns every copy in another direction.
    pub turns: bool,
    /// Copies stand on slopes like nails instead of like trees.
    pub leans: bool,
    /// Another number spreads them in another way.
    pub seed: u32,
}

impl Default for Scatter {
    fn default() -> Self {
        Self { count: 40, variation: 0.2, turns: true, leans: false, seed: 1 }
    }
}

/// Repeatable random numbers.
struct Random(u64);

impl Random {
    /// Every copy has its own numbers, so that it stays the same when others are added.
    fn new(seed: u32, copy: usize) -> Self {
        Self((u64::from(seed) << 32) ^ copy as u64)
    }

    /// From 0 to 1.
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The part of a shape that copies can stand on.
pub struct Ground {
    /// Object that it belongs to.
    pub id: ObjectId,
    corners: Vec<[Vec3; 3]>,
    /// Area of each triangle and all before it.
    areas: Vec<f32>,
}

impl Ground {
    /// Which way a side has to face so that copies get to all that belongs to it: hills count
    /// as a whole, walls only on the side of `normal`.
    pub fn side(normal: Vec3) -> Vec3 {
        if normal.y > 0.35 { Vec3::Y } else { normal }
    }

    /// All faces of a shape in the scene that look towards a direction.
    pub fn new(shape: &Instance, toward: Vec3) -> Self {
        let mesh = &shape.mesh.mesh;
        let points: Vec<Vec3> = mesh.positions.iter().map(|&p| shape.world.transform_point3(p)).collect();
        let to_world = shape.world.inverse().transpose();
        let (mut corners, mut areas, mut total) = (Vec::new(), Vec::new(), 0.0);
        for (i, face) in mesh.faces.iter().enumerate() {
            let normal = to_world.transform_vector3(mesh.face_normal(i)).normalize_or_zero();
            if normal.dot(toward) < 0.5 {
                continue;
            }
            for triangle in triangulate(mesh, &face.verts) {
                let [a, b, c] = triangle.map(|v| points[v as usize]);
                // Corners go around the side that is outside, also in mirrored shapes.
                let [b, c] = if (b - a).cross(c - a).dot(normal) < 0.0 { [c, b] } else { [b, c] };
                total += (b - a).cross(c - a).length() * 0.5;
                corners.push([a, b, c]);
                areas.push(total);
            }
        }
        Self { id: shape.id, corners, areas }
    }

    fn point(&self, random: &mut Random) -> (Vec3, Vec3) {
        let wanted = random.next() * self.areas.last().copied().unwrap_or(0.0);
        let i = self.areas.partition_point(|&a| a < wanted).min(self.corners.len() - 1);
        let [a, b, c] = self.corners[i];
        let (mut u, mut v) = (random.next(), random.next());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        (a + (b - a) * u + (c - a) * v, (b - a).cross(c - a).normalize_or(Vec3::Y))
    }

    /// Places for copies with their normals, spread evenly. More copies leave the others where
    /// they are.
    pub fn places(&self, how: &Scatter) -> Vec<(Vec3, Vec3)> {
        let mut out: Vec<(Vec3, Vec3)> = Vec::new();
        if self.areas.last().is_none_or(|&all| all <= 0.0) {
            return out;
        }
        for copy in 0..how.count.min(MOST_COPIES) {
            let mut random = Random::new(how.seed, copy);
            let tries = (0..TRIES).map(|_| {
                let place = self.point(&mut random);
                let room = out.iter().map(|o| o.0.distance_squared(place.0)).fold(f32::INFINITY, f32::min);
                (place, room)
            });
            out.extend(tries.max_by(|a, b| a.1.total_cmp(&b.1)).map(|(place, _)| place));
        }
        out
    }
}

/// A subtree, parents first, and where its top is in the world.
pub(crate) type Source = (Vec<Arc<Object>>, Mat4);

/// Something that is scattered, with the point of it that touches the ground.
#[derive(Clone, Copy, Debug)]
pub struct Seed {
    pub id: ObjectId,
    pub foot: Vec3,
}

impl Evaluator {
    /// Objects as they can be scattered; those with nothing to see are left out.
    pub fn seeds(&mut self, doc: &Document, ids: &[ObjectId]) -> Vec<Seed> {
        let boxes = self.boxes(doc, ids).into_iter();
        boxes.map(|(id, b)| Seed { id, foot: b.center().with_y(b.min.y) }).collect()
    }
}

impl Document {
    /// Puts linked copies on a surface, a random one of `seeds` at every place. Returns the
    /// new group that holds them.
    pub fn scatter(&mut self, seeds: &[Seed], ground: &Ground, how: &Scatter, name: &str) -> Result<ObjectId, String> {
        if seeds.is_empty() {
            return Err("select something first".into());
        }
        if self.subtrees(&seeds.iter().map(|s| s.id).collect::<Vec<_>>()).contains(&ground.id) {
            return Err("an object cannot be scattered on itself".into());
        }
        let places = ground.places(how);
        if places.is_empty() {
            return Err("nothing can stand on this side".into());
        }
        let mut sources = Vec::new();
        for seed in seeds {
            // One of them stands at each place, which can always be this one.
            let [(parts, world)] = &self.copy_sources(&[seed.id], places.len())?[..] else { continue };
            sources.push((parts.clone(), *world, seed.foot));
        }
        let points: Vec<Vec3> = places.iter().map(|p| p.0).collect();
        let group = self.add_copy_group(&points, name)?;
        for (i, (point, normal)) in places.into_iter().enumerate() {
            let mut random = Random::new(how.seed ^ 0x5bd1_e995, i);
            let [pick, turn, size] = [(); 3].map(|()| random.next());
            let (parts, world, foot) = &sources[(pick * sources.len() as f32) as usize % sources.len()];
            let turn = if how.turns { Quat::from_rotation_y(turn * std::f32::consts::TAU) } else { Quat::IDENTITY };
            let lean = if how.leans { Quat::from_rotation_arc(Vec3::Y, normal) } else { Quat::IDENTITY };
            let size = 1.0 + (size * 2.0 - 1.0) * how.variation.clamp(0.0, 0.9);
            let place = Mat4::from_scale_rotation_translation(Vec3::splat(size), lean * turn, point);
            let id = self.add_copy(parts, group)?;
            self.set_world_matrix(id, place * Mat4::from_translation(-*foot) * *world)?;
        }
        Ok(group)
    }

    /// Objects with everything below them and their place in the world, ready to be copied
    /// together to a number of places.
    pub(crate) fn copy_sources(&mut self, ids: &[ObjectId], places: usize) -> Result<Vec<Source>, String> {
        let mut sources = Vec::new();
        for &id in ids {
            self.link(id)?;
            let parts = self.subtree(id).into_iter().map(|id| self.require(id).cloned());
            sources.push((parts.collect::<Result<Vec<_>, _>>()?, self.world_matrix(id)));
        }
        let count: usize = sources.iter().map(|s| s.0.len()).sum();
        if count * places > MOST_OBJECTS {
            return Err("this would make too many objects; use fewer copies".into());
        }
        Ok(sources)
    }

    /// Adds an empty group in the middle of the places that get copies.
    pub(crate) fn add_copy_group(&mut self, points: &[Vec3], name: &str) -> Result<ObjectId, String> {
        let middle = points.iter().sum::<Vec3>() / points.len().max(1) as f32;
        let group = self.add(Object::new(name, None))?;
        self.set_world_matrix(group, Mat4::from_translation(middle))?;
        Ok(group)
    }

    /// Adds a copy of a whole subtree, whose parents come first.
    pub(crate) fn add_copy(&mut self, parts: &[Arc<Object>], parent: ObjectId) -> Result<ObjectId, String> {
        let mut copies: HashMap<ObjectId, ObjectId> = HashMap::new();
        for part in parts {
            let parent = part.parent.and_then(|p| copies.get(&p).copied()).unwrap_or(parent);
            let copy = Object { parent: Some(parent), follows: None, weights: None, ..Object::clone(part) };
            copies.insert(part.id, self.add(copy)?);
        }
        self.remap(&copies)?;
        Ok(copies[&parts[0].id])
    }
}
