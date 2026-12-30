//! Edges that show the form of a selected or hovered shape.

use glam::Vec3;
use polyonga_core::geometry::Mesh;
use polyonga_core::geometry::topology::{EdgeMap, feature_edges, unique_edges};
use polyonga_core::{Evaluated, Instance};
use polyonga_render::{Camera, Projection};
use std::collections::HashMap;
use std::sync::Arc;

type Edge = (u32, u32);

/// Flat shapes show every edge that bends more than this.
const VISIBLE_BEND: f32 = 28.0;

/// Edge inside of a round surface, which only shows where the surface turns away.
struct Soft {
    edge: Edge,
    normals: [Vec3; 2],
}

struct Entry {
    /// Keeps the address, which is the key, from being used again.
    _mesh: Arc<Evaluated>,
    sharp: Vec<Edge>,
    soft: Vec<Soft>,
}

/// Edges of meshes that were highlighted recently.
#[derive(Default)]
pub struct EdgeCache(HashMap<usize, Entry>);

impl EdgeCache {
    /// Forgets poses that nobody else shows any more, because they never come back. Once for
    /// every picture is enough.
    pub fn tidy(&mut self) {
        if self.0.len() > 16 {
            self.0.retain(|_, entry| Arc::strong_count(&entry._mesh) > 1);
        }
    }

    pub fn get(&mut self, instance: &Instance, camera: &Camera) -> Vec<Edge> {
        let mesh = &instance.mesh;
        let entry = self.0.entry(Arc::as_ptr(mesh) as usize).or_insert_with(|| {
            let smooth = mesh.normals.as_ref().map(|n| n.angle());
            let sharp = feature_edges(&mesh.mesh, smooth.unwrap_or(VISIBLE_BEND).to_radians());
            let soft = if smooth.is_some() { soft_edges(&mesh.mesh, &sharp) } else { Vec::new() };
            Entry { _mesh: mesh.clone(), sharp, soft }
        });
        let to_local = instance.world.inverse();
        let positions = &mesh.mesh.positions;
        let to_eye = |at: Vec3| match camera.projection {
            Projection::Perspective => to_local.transform_point3(camera.eye()) - at,
            Projection::Orthographic => to_local.transform_vector3(camera.backward()),
        };
        let is_rim = |soft: &&Soft| {
            let to_eye = to_eye(positions[soft.edge.0 as usize]);
            (soft.normals[0].dot(to_eye) > 0.0) != (soft.normals[1].dot(to_eye) > 0.0)
        };
        entry.sharp.iter().copied().chain(entry.soft.iter().filter(is_rim).map(|s| s.edge)).collect()
    }
}

/// All edges between two faces, except the sharp ones, which are sorted.
fn soft_edges(mesh: &Mesh, sharp: &[Edge]) -> Vec<Soft> {
    let map = EdgeMap::new(mesh);
    let edges = unique_edges(mesh).into_iter().filter(|e| sharp.binary_search(e).is_err());
    edges
        .filter_map(|(a, b)| {
            let normals = [mesh.face_normal(map.face(a, b)?), mesh.face_normal(map.face(b, a)?)];
            Some(Soft { edge: (a, b), normals })
        })
        .collect()
}
