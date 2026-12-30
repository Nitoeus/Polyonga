use crate::mesh::Mesh;

/// Faces around each vertex, in one list.
pub struct Surroundings {
    starts: Vec<u32>,
    faces: Vec<u32>,
}

impl Surroundings {
    pub fn new(mesh: &Mesh) -> Self {
        let mut starts = vec![0; mesh.positions.len() + 1];
        for &v in mesh.faces.iter().flat_map(|f| &f.verts) {
            starts[v as usize + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        let mut faces = vec![0; starts[starts.len() - 1] as usize];
        for (f, face) in mesh.faces.iter().enumerate() {
            for &v in &face.verts {
                faces[next[v as usize] as usize] = f as u32;
                next[v as usize] += 1;
            }
        }
        Self { starts, faces }
    }

    pub fn of(&self, vertex: u32) -> &[u32] {
        let v = vertex as usize;
        &self.faces[self.starts[v] as usize..self.starts[v + 1] as usize]
    }

    /// Every face at any of the vertices once, sorted.
    pub fn faces_of(&self, verts: &[u32]) -> Vec<u32> {
        let mut out: Vec<u32> = verts.iter().flat_map(|&v| self.of(v).iter().copied()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}
