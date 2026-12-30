//! Meshes whose two sides mirror each other.

use crate::mesh::Mesh;
use crate::modifiers::Axis;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Mirror plane across an axis, in the space of the mesh.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    pub axis: Axis,
    pub at: f32,
}

impl Plane {
    /// Through the middle of a mesh.
    pub fn middle(mesh: &Mesh, axis: Axis) -> Self {
        let bounds = mesh.bounds();
        Self { axis, at: if bounds.is_empty() { 0.0 } else { bounds.center().dot(axis.vec()) } }
    }

    /// The origin or the middle, whichever has more vertices that mirror each other. The
    /// middle alone would be wrong for a mesh whose one side was already changed.
    pub fn best(mesh: &Mesh, axis: Axis) -> Self {
        let (origin, middle) = (Self { axis, at: 0.0 }, Self::middle(mesh, axis));
        let pairs = |plane: &Self| plane.twins(mesh).iter().flatten().count();
        if pairs(&origin) >= pairs(&middle) { origin } else { middle }
    }

    /// Distance to the plane, negative on the lower side.
    pub fn side(&self, p: Vec3) -> f32 {
        p.dot(self.axis.vec()) - self.at
    }

    pub fn mirror(&self, p: Vec3) -> Vec3 {
        p - self.axis.vec() * (2.0 * self.side(p))
    }

    /// Counterpart of every vertex on the other side. Vertices on the plane are their own.
    pub fn twins(&self, mesh: &Mesh) -> Vec<Option<u32>> {
        let bounds = mesh.bounds();
        let reach = (bounds.size().max_element() * 1e-4).max(1e-6);
        let cell = |p: Vec3| ((p - bounds.min) / (reach * 4.0)).floor().as_ivec3();
        // Vertices of a cell form a chain: the last one, then the one before each.
        let mut last = HashMap::with_capacity(mesh.positions.len());
        let mut before = vec![None; mesh.positions.len()];
        for (v, &p) in mesh.positions.iter().enumerate() {
            before[v] = last.insert(cell(p), v as u32);
        }
        let nearest = |p: Vec3| {
            let (low, high) = (cell(p - reach), cell(p + reach));
            let mut best: Option<(f32, u32)> = None;
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        let mut next = last.get(&glam::ivec3(x, y, z)).copied();
                        while let Some(v) = next {
                            let distance = mesh.positions[v as usize].distance(p);
                            if distance <= reach && best.is_none_or(|b| distance < b.0) {
                                best = Some((distance, v));
                            }
                            next = before[v as usize];
                        }
                    }
                }
            }
            best.map(|b| b.1)
        };
        let twin = |(v, &p): (usize, &Vec3)| {
            if self.side(p).abs() <= reach * 0.5 { Some(v as u32) } else { nearest(self.mirror(p)) }
        };
        mesh.positions.iter().enumerate().map(twin).collect()
    }

    /// Makes the counterparts of moved vertices follow. `weights` tells which vertices of
    /// `start` were moved and how far. Where both sides were moved, the stronger one counts,
    /// or else the side with more of the selection.
    pub fn follow(&self, start: &Mesh, moved: &mut Mesh, weights: &[(u32, f32)], twins: &[Option<u32>]) {
        let known: HashMap<u32, f32> = weights.iter().copied().collect();
        let side = |v: u32| self.side(start.positions[v as usize]);
        let lean: f32 = weights.iter().map(|&(v, weight)| side(v) * weight).sum();
        let lead = if lean < -1e-4 { -1.0 } else { 1.0 };
        let mut changes = Vec::new();
        for &(v, weight) in weights {
            let Some(twin) = twins[v as usize] else { continue };
            let p = moved.positions[v as usize];
            if twin == v {
                changes.push((v, p - self.axis.vec() * self.side(p)));
                continue;
            }
            let other = known.get(&twin).copied().unwrap_or(0.0);
            if weight > other || (weight == other && side(v) * lead > 0.0) {
                changes.push((twin, self.mirror(p)));
            }
        }
        for (v, p) in changes {
            moved.positions[v as usize] = p;
        }
    }
}
