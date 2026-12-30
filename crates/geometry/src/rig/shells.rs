//! Splits a mesh into the parts that hang together.

use crate::mesh::Mesh;
use crate::triangulate::triangulate;
use glam::Vec3;
use std::collections::HashMap;

/// A connected part of a mesh.
pub struct Shell {
    pub verts: Vec<u32>,
    pub triangles: Vec<[u32; 3]>,
}

pub fn shells(mesh: &Mesh) -> Vec<Shell> {
    let mut group: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    // Points in the same place belong together, also when the faces do not share them.
    let mut places: HashMap<[u32; 3], u32> = HashMap::with_capacity(group.len());
    for (v, p) in mesh.positions.iter().enumerate() {
        let first = *places.entry((*p + Vec3::ZERO).to_array().map(f32::to_bits)).or_insert(v as u32);
        join(&mut group, first, v as u32);
    }
    for face in &mesh.faces {
        for (a, b) in face.edges() {
            join(&mut group, a, b);
        }
    }
    let mut slots: HashMap<u32, usize> = HashMap::new();
    let mut out: Vec<Shell> = Vec::new();
    for v in 0..group.len() as u32 {
        let slot = *slots.entry(find(&mut group, v)).or_insert_with(|| {
            out.push(Shell { verts: Vec::new(), triangles: Vec::new() });
            out.len() - 1
        });
        out[slot].verts.push(v);
    }
    for face in &mesh.faces {
        let Some(&first) = face.verts.first() else { continue };
        let slot = slots[&find(&mut group, first)];
        out[slot].triangles.extend(triangulate(mesh, &face.verts));
    }
    out
}

fn find(group: &mut [u32], mut v: u32) -> u32 {
    while group[v as usize] != v {
        group[v as usize] = group[group[v as usize] as usize];
        v = group[v as usize];
    }
    v
}

fn join(group: &mut [u32], a: u32, b: u32) {
    let (a, b) = (find(group, a), find(group, b));
    group[a.max(b) as usize] = a.min(b);
}
