//! Binary STL for 3D printing: one closed list of triangles without colors.

use crate::Selection;
use glam::Vec3;
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::{Document, Evaluator};

/// STL files are read in millimeters, and models are built in meters.
const MILLIMETERS: f32 = 1000.0;

pub fn encode(doc: &Document, selection: &Selection) -> Vec<u8> {
    let mut triangles: Vec<[Vec3; 3]> = Vec::new();
    for instance in Evaluator::default().scene(doc).into_iter().filter(|i| selection.contains(i.id)) {
        let mut mesh = instance.mesh.mesh.clone();
        mesh.transform(instance.world);
        for face in &mesh.faces {
            let corners = triangulate(&mesh, &face.verts).into_iter();
            triangles.extend(corners.map(|t| t.map(|v| upright(mesh.positions[v as usize]))));
        }
    }
    // Printers cannot use triangles without an area.
    triangles.retain(|t| normal(t) != Vec3::ZERO);
    let mut out = b"Polyonga".to_vec();
    out.resize(80, b' ');
    out.extend((triangles.len() as u32).to_le_bytes());
    for triangle in &triangles {
        for v in [normal(triangle)].iter().chain(triangle) {
            out.extend(v.to_array().into_iter().flat_map(f32::to_le_bytes));
        }
        out.extend(0u16.to_le_bytes());
    }
    out
}

/// Printing programs expect Z to point up.
fn upright(p: Vec3) -> Vec3 {
    Vec3::new(p.x, -p.z, p.y) * MILLIMETERS
}

fn normal([a, b, c]: &[Vec3; 3]) -> Vec3 {
    (*b - *a).cross(*c - *a).normalize_or_zero()
}
