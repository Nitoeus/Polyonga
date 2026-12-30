//! Shaping a mesh with brushes. Only positions change, so a closed mesh stays closed.

mod brush;
mod surroundings;

pub use brush::Brush;
pub use surroundings::Surroundings;

use crate::bvh::Bvh;
use crate::field::closest;
use crate::mesh::{Bounds, Mesh};
use crate::normals::Normals;
use crate::symmetry::Plane;
use brush::Pull;
use glam::Vec3;

/// Way between two touches of a brush, as a part of its radius.
const SPACING: f32 = 0.25;

/// Size and force of a brush in meters, whatever the scale of the object is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub brush: Brush,
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// Does the opposite: dents, sharpens or spreads.
    pub invert: bool,
    /// Repeats everything on the other side.
    pub plane: Option<Plane>,
}

/// A mesh that is being shaped, with everything that finds its parts quickly.
pub struct Sculptor {
    mesh: Mesh,
    /// Real size of one unit along each axis.
    scale: Vec3,
    around: Surroundings,
    tree: Bvh,
    is_tree_old: bool,
    normals: Option<Normals>,
    /// Vertices held by the grab brush: number, start and how far they follow.
    held: Vec<(Vec<(u32, f32)>, bool)>,
    start: Vec<(u32, Vec3)>,
    changed: Vec<u32>,
}

impl Sculptor {
    /// `smooth` is the largest angle that is shaded as one surface.
    pub fn new(mesh: Mesh, scale: Vec3, smooth: f32) -> Self {
        Self {
            scale: scale.abs().max(Vec3::splat(1e-6)),
            around: Surroundings::new(&mesh),
            tree: Bvh::new(&mesh),
            is_tree_old: false,
            normals: (smooth > 0.0).then(|| Normals::smooth(&mesh, smooth)),
            held: Vec::new(),
            start: Vec::new(),
            changed: Vec::new(),
            mesh,
        }
    }

    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    pub fn normals(&self) -> Option<&Normals> {
        self.normals.as_ref()
    }

    /// Place and normal of the surface on a ray, in the space of the mesh.
    pub fn hit(&mut self, origin: Vec3, dir: Vec3) -> Option<(Vec3, Vec3)> {
        if std::mem::take(&mut self.is_tree_old) {
            self.tree.refit(&self.mesh);
        }
        let (distance, face) = self.tree.hit(origin, dir)?;
        Some((origin + dir * distance, self.mesh.face_normal(face)))
    }

    /// Place and normal of the surface closest to a point.
    pub fn closest(&self, point: Vec3) -> Option<(Vec3, Vec3)> {
        let mut best: Option<(f32, Vec3, usize)> = None;
        for (f, face) in self.mesh.faces.iter().enumerate() {
            let at = |i: usize| self.mesh.positions[face.verts[i] as usize];
            for i in 2..face.verts.len() {
                let on = closest(point, [at(0), at(i - 1), at(i)]);
                let distance = on.distance_squared(point);
                if best.is_none_or(|b| distance < b.0) {
                    best = Some((distance, on, f));
                }
            }
        }
        best.map(|(_, on, f)| (on, self.mesh.face_normal(f)))
    }

    /// Touches the surface once. The place and the normal are in the space of the mesh.
    pub fn touch(&mut self, settings: &Settings, place: Vec3, normal: Vec3) {
        let sides = self.sides(settings.plane, place, normal);
        let pulls: Vec<Vec<Pull>> = sides.iter().map(|&(p, n)| self.pulls(settings, p, n)).collect();
        self.apply(pulls, settings);
    }

    /// Touches along the way between two places of the surface, leaving out the first one.
    /// Returns the last touched place, where the next part of a stroke goes on.
    pub fn stroke(&mut self, settings: &Settings, from: (Vec3, Vec3), to: (Vec3, Vec3)) -> (Vec3, Vec3) {
        let step = settings.radius * SPACING;
        let length = ((to.0 - from.0) * self.scale).length();
        let count = (length / step).floor().min(64.0) as usize;
        let mut last = from;
        for i in 1..=count {
            let t = i as f32 * step / length;
            let normal = from.1.lerp(to.1, t).normalize_or(to.1);
            last = (from.0.lerp(to.0, t), normal);
            self.touch(settings, last.0, last.1);
        }
        last
    }

    /// Takes hold of the surface for [`Self::drag`].
    pub fn grab(&mut self, settings: &Settings, place: Vec3) {
        let sides = self.sides(settings.plane, place, Vec3::ZERO);
        self.held = sides.iter().enumerate().map(|(i, &(p, _))| (self.weights(p, settings.radius), i > 0)).collect();
        let mut held: Vec<u32> = self.held.iter().flat_map(|(w, _)| w.iter().map(|w| w.0)).collect();
        held.sort_unstable();
        held.dedup();
        self.start = held.into_iter().map(|v| (v, self.mesh.positions[v as usize])).collect();
    }

    /// Moves what [`Self::grab`] took, by an offset from its start in the space of the mesh.
    pub fn drag(&mut self, settings: &Settings, offset: Vec3) {
        for &(v, p) in &self.start {
            self.mesh.positions[v as usize] = p;
        }
        let offset = offset * self.scale * (settings.strength * 2.0).min(1.0);
        let mirrored =
            settings.plane.map_or(offset, |plane| offset - plane.axis.vec() * (2.0 * plane.axis.vec().dot(offset)));
        let pulls = self.held.iter().map(|(weights, is_other)| {
            let way = if *is_other { mirrored } else { offset };
            weights.iter().map(|&(vertex, weight)| Pull { vertex, way, weight }).collect()
        });
        let pulls = pulls.collect();
        self.changed.extend(self.start.iter().map(|s| s.0));
        self.apply(pulls, settings);
    }

    /// Faces whose place or normal is different since the last call, sorted.
    pub fn take_changes(&mut self) -> Vec<u32> {
        self.changed.sort_unstable();
        self.changed.dedup();
        let changed = std::mem::take(&mut self.changed);
        let mut faces = self.around.faces_of(&changed);
        if let Some(normals) = &mut self.normals {
            // The neighbors of a moved vertex get other normals too.
            let mut verts: Vec<u32> =
                faces.iter().flat_map(|&f| self.mesh.faces[f as usize].verts.iter().copied()).collect();
            verts.sort_unstable();
            verts.dedup();
            normals.update(&self.mesh, &self.around, &verts);
            faces = self.around.faces_of(&verts);
        }
        faces
    }

    fn sides(&self, plane: Option<Plane>, place: Vec3, normal: Vec3) -> Vec<(Vec3, Vec3)> {
        let other = plane.map(|plane| {
            let axis = plane.axis.vec();
            (plane.mirror(place), normal - axis * (2.0 * axis.dot(normal)))
        });
        std::iter::once((place, normal)).chain(other).collect()
    }

    /// Vertices within a real distance of a place, with 1 in the middle fading to 0.
    fn weights(&self, place: Vec3, radius: f32) -> Vec<(u32, f32)> {
        let reach = radius / self.scale;
        let mut verts = Vec::new();
        self.tree.inside(Bounds { min: place - reach, max: place + reach }, |t| verts.extend(t));
        verts.sort_unstable();
        verts.dedup();
        let weight = |v: u32| {
            let t = ((self.mesh.positions[v as usize] - place) * self.scale).length() / radius;
            (t < 1.0).then_some((v, (1.0 - t * t) * (1.0 - t * t)))
        };
        verts.into_iter().filter_map(weight).collect()
    }

    /// Moves vertices by real distances. Where both sides reach a vertex, it moves by the
    /// middle of both ways, so the seam gets neither a ridge nor a double push.
    fn apply(&mut self, pulls: Vec<Vec<Pull>>, settings: &Settings) {
        let mut all: Vec<Pull> = pulls.into_iter().flatten().collect();
        all.sort_by_key(|p| p.vertex);
        for same in all.chunk_by(|a, b| a.vertex == b.vertex) {
            let sum: f32 = same.iter().map(|p| p.weight).sum();
            let most = same.iter().map(|p| p.weight).fold(0.0, f32::max);
            if sum <= 0.0 {
                continue;
            }
            let mut way = same.iter().map(|p| p.way * p.weight).sum::<Vec3>() * (most / sum);
            let position = &mut self.mesh.positions[same[0].vertex as usize];
            if let Some(plane) = settings.plane {
                let axis = plane.axis as usize;
                if plane.side(*position).abs() * self.scale[axis] < settings.radius * 1e-4 {
                    way[axis] = 0.0;
                }
            }
            *position += way / self.scale;
            self.changed.push(same[0].vertex);
        }
        self.is_tree_old = true;
    }
}
