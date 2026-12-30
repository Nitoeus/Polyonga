use crate::sharp::edge_key;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// A face slot with this bit set stores a palette swatch index directly,
/// instead of pointing at one of the owning object's color slots.
pub const DIRECT_SWATCH: u16 = 0x8000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Face {
    /// Vertex indices, counter-clockwise when seen from outside.
    pub verts: Vec<u32>,
    /// Color slot of the face, see [`DIRECT_SWATCH`].
    #[serde(default)]
    pub slot: u16,
}

impl Face {
    pub fn new(verts: impl Into<Vec<u32>>, slot: u16) -> Self {
        Self { verts: verts.into(), slot }
    }

    /// Directed edges of the face loop.
    pub fn edges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let n = self.verts.len();
        (0..n).map(move |i| (self.verts[i], self.verts[(i + 1) % n]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub const EMPTY: Self = Self { min: Vec3::INFINITY, max: Vec3::NEG_INFINITY };

    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Self {
        points.into_iter().fold(Self::EMPTY, |b, p| Self { min: b.min.min(p), max: b.max.max(p) })
    }

    pub fn union(self, other: Self) -> Self {
        Self { min: self.min.min(other.min), max: self.max.max(other.max) }
    }

    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }

    pub fn center(&self) -> Vec3 {
        if self.is_empty() { Vec3::ZERO } else { (self.min + self.max) * 0.5 }
    }

    pub fn size(&self) -> Vec3 {
        if self.is_empty() { Vec3::ZERO } else { self.max - self.min }
    }

    pub fn corners(self) -> [Vec3; 8] {
        let pick = |i: usize, bit: usize, axis: usize| if i & bit == 0 { self.min[axis] } else { self.max[axis] };
        std::array::from_fn(|i| Vec3::new(pick(i, 1, 0), pick(i, 2, 1), pick(i, 4, 2)))
    }
}

/// Polygon mesh with n-gon faces and shared vertices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub faces: Vec<Face>,
    /// Edges that stay sharp on smooth objects, see [`crate::sharp::edge_key`].
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sharp: BTreeSet<(u32, u32)>,
}

impl Mesh {
    pub fn push_vertex(&mut self, p: Vec3) -> u32 {
        self.positions.push(p);
        (self.positions.len() - 1) as u32
    }

    pub fn push_face(&mut self, verts: impl Into<Vec<u32>>, slot: u16) {
        self.faces.push(Face::new(verts, slot));
    }

    /// Checks that every index is valid; used on data that comes from files or tools.
    pub fn validate(&self) -> Result<(), String> {
        if self.positions.iter().any(|p| !p.is_finite()) {
            return Err("mesh has a non-finite vertex".into());
        }
        let n = self.positions.len() as u32;
        if self.sharp.iter().any(|&(a, b)| a >= b || b >= n) {
            return Err("mesh has a sharp edge that does not exist".into());
        }
        for (i, face) in self.faces.iter().enumerate() {
            if face.verts.len() < 3 {
                return Err(format!("face {i} has fewer than 3 vertices"));
            }
            if face.verts.iter().any(|&v| v >= n) {
                return Err(format!("face {i} uses a vertex that does not exist"));
            }
        }
        Ok(())
    }

    /// Area-weighted normal (Newell's method); not normalized.
    pub fn area_vector(&self, verts: &[u32]) -> Vec3 {
        let Some(&first) = verts.first() else { return Vec3::ZERO };
        let origin = self.positions[first as usize];
        let mut sum = Vec3::ZERO;
        for i in 0..verts.len() {
            let a = self.positions[verts[i] as usize] - origin;
            let b = self.positions[verts[(i + 1) % verts.len()] as usize] - origin;
            sum += a.cross(b);
        }
        sum * 0.5
    }

    pub fn face_normal(&self, face: usize) -> Vec3 {
        self.area_vector(&self.faces[face].verts).normalize_or_zero()
    }

    pub fn face_center(&self, face: usize) -> Vec3 {
        let verts = &self.faces[face].verts;
        verts.iter().map(|&v| self.positions[v as usize]).sum::<Vec3>() / verts.len().max(1) as f32
    }

    pub fn triangle_count(&self) -> usize {
        self.faces.iter().map(|f| f.verts.len().saturating_sub(2)).sum()
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::from_points(self.positions.iter().copied())
    }

    pub fn volume(&self) -> f32 {
        let mut volume = 0.0;
        for face in &self.faces {
            let a = self.positions[face.verts[0] as usize];
            for w in face.verts[1..].windows(2) {
                let b = self.positions[w[0] as usize];
                let c = self.positions[w[1] as usize];
                volume += a.dot(b.cross(c)) / 6.0;
            }
        }
        volume
    }

    pub fn translate(&mut self, offset: Vec3) {
        self.positions.iter_mut().for_each(|p| *p += offset);
    }

    /// True when every face has the same points, wherever they are and whatever color it has.
    pub fn has_same_faces(&self, other: &Self) -> bool {
        self.positions.len() == other.positions.len()
            && self.faces.len() == other.faces.len()
            && self.faces.iter().zip(&other.faces).all(|(a, b)| a.verts == b.verts)
    }

    /// Applies a matrix and keeps faces pointing outwards when it mirrors.
    pub fn transform(&mut self, matrix: Mat4) {
        self.positions.iter_mut().for_each(|p| *p = matrix.transform_point3(*p));
        if matrix.determinant() < 0.0 {
            self.flip();
        }
    }

    pub fn flip(&mut self) {
        self.faces.iter_mut().for_each(|f| f.verts.reverse());
    }

    pub fn append(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        self.sharp.extend(other.sharp.iter().map(|(a, b)| (a + base, b + base)));
        self.positions.extend_from_slice(&other.positions);
        self.faces.extend(
            other.faces.iter().map(|f| Face::new(f.verts.iter().map(|v| v + base).collect::<Vec<_>>(), f.slot)),
        );
    }

    /// Merges vertices closer than `epsilon` and removes faces that collapse.
    pub fn weld(&mut self, epsilon: f32) {
        let cell = epsilon * 2.0;
        let key = |p: Vec3| (p / cell).floor().as_i64vec3();
        let mut grid: HashMap<glam::I64Vec3, Vec<u32>> = HashMap::new();
        let mut kept: Vec<Vec3> = Vec::with_capacity(self.positions.len());
        let mut remap = Vec::with_capacity(self.positions.len());
        for &p in &self.positions {
            let base = key(p);
            let mut found = None;
            'search: for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        let Some(bucket) = grid.get(&base.wrapping_add(glam::I64Vec3::new(x, y, z))) else { continue };
                        if let Some(&v) =
                            bucket.iter().find(|&&v| kept[v as usize].distance_squared(p) <= epsilon * epsilon)
                        {
                            found = Some(v);
                            break 'search;
                        }
                    }
                }
            }
            remap.push(found.unwrap_or_else(|| {
                kept.push(p);
                let v = (kept.len() - 1) as u32;
                grid.entry(base).or_default().push(v);
                v
            }));
        }
        self.positions = kept;
        self.remap(|v| remap[v as usize]);
        self.drop_degenerate();
    }

    /// Removes repeated vertices and zero-width spikes, then empty faces and unused vertices.
    pub fn drop_degenerate(&mut self) {
        for face in &mut self.faces {
            simplify_loop(&mut face.verts);
        }
        self.faces.retain(|f| f.verts.len() >= 3);
        self.drop_unused();
    }

    pub fn drop_unused(&mut self) {
        let mut remap = vec![u32::MAX; self.positions.len()];
        let mut kept = Vec::with_capacity(self.positions.len());
        for face in &mut self.faces {
            for v in &mut face.verts {
                let slot = &mut remap[*v as usize];
                if *slot == u32::MAX {
                    *slot = kept.len() as u32;
                    kept.push(self.positions[*v as usize]);
                }
                *v = *slot;
            }
        }
        self.positions = kept;
        let edges = std::mem::take(&mut self.sharp);
        let moved = edges.iter().map(|&(a, b)| edge_key(remap[a as usize], remap[b as usize]));
        self.sharp = moved.filter(|e| e.1 != u32::MAX).collect();
    }
}

fn simplify_loop(verts: &mut Vec<u32>) {
    loop {
        let n = verts.len();
        if n < 3 {
            verts.clear();
            return;
        }
        if let Some(i) = (0..n).find(|&i| verts[i] == verts[(i + 1) % n]) {
            verts.remove(i);
        } else if let Some(i) = (0..n).find(|&i| verts[i] == verts[(i + 2) % n]) {
            // a, b, a: the loop runs out to b and straight back.
            let (x, y) = ((i + 1) % n, (i + 2) % n);
            verts.remove(x.max(y));
            verts.remove(x.min(y));
        } else {
            return;
        }
    }
}
