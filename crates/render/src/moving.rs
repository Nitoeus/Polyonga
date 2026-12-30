//! Vertices of a surface that is bent again for every picture.

use crate::pipelines::Vertex;
use polyonga_core::Evaluated;
use polyonga_core::geometry::triangulate::triangulate;

/// Everything about the vertices that stays the same, and the vertices of the last pose.
pub struct Moving {
    /// Point of the mesh, and the place of its normal: that of a corner, or of a face where
    /// the surface is flat.
    from: Vec<(u32, u32)>,
    vertices: Vec<Vertex>,
}

impl Moving {
    pub fn new(shown: &Evaluated) -> Self {
        let mesh = &shown.mesh;
        let count = mesh.triangle_count() * 3;
        let (mut from, mut vertices) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for (index, face) in mesh.faces.iter().enumerate() {
            let end = from.len() + super::meshes::corners(face.verts.len()) as usize;
            let normal = |v| shown.normals.as_ref().map_or(index, |n| n.corner(mesh, index, v)) as u32;
            from.extend(triangulate(mesh, &face.verts).into_iter().flatten().map(|v| (v, normal(v))));
            from.resize(end, face.verts.first().map_or((0, 0), |&v| (v, normal(v))));
            for &(v, _) in &from[vertices.len()..] {
                let uv = shown.uvs.as_ref().map_or([0.0; 2], |u| u.at(mesh, index, v).to_array());
                let swatch = u32::from(shown.swatches[index]);
                vertices.push(Vertex { position: [0.0; 3], normal: [0.0; 3], swatch, uv });
            }
        }
        Self { from, vertices }
    }

    /// The vertices in another pose of the same surface.
    pub fn in_pose(&mut self, shown: &Evaluated) -> &[Vertex] {
        let mesh = &shown.mesh;
        let flat: Vec<_>;
        let normals = match &shown.normals {
            Some(normals) => normals.corners(),
            None => {
                flat = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
                &flat
            }
        };
        for (vertex, &(v, normal)) in self.vertices.iter_mut().zip(&self.from) {
            vertex.position = mesh.positions[v as usize].to_array();
            vertex.normal = normals[normal as usize].to_array();
        }
        &self.vertices
    }
}
