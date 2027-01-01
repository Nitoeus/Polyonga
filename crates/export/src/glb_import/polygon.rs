//! Faces with any number of corners.

use glam::Vec3;
use polyonga_core::geometry::Mesh;
use polyonga_core::geometry::triangulate::triangulate;

/// Larger faces are always cut into triangles.
pub const MOST_SIDES: usize = 256;
/// Faces up to this size are cheap to cut.
const FEW_SIDES: usize = 64;
/// The time to cut a face grows with the third power of its corners.
const MOST_EFFORT: u64 = 4_000_000_000;

/// Cuts faces, as long as it does not take too long.
#[derive(Default)]
pub struct Cutter {
    effort: u64,
    /// Whether a face was cut without care.
    pub is_rough: bool,
}

impl Cutter {
    /// A face without corners that follow at the same place. Large ones and those that touch
    /// themselves become triangles.
    pub fn cut(&mut self, corners: &[u32], positions: &[Vec3]) -> Vec<Vec<u32>> {
        let at = |v: u32| positions.get(v as usize).copied().unwrap_or_default();
        let mut out: Vec<u32> = corners.to_vec();
        out.dedup_by(|a, b| at(*a) == at(*b));
        while out.len() > 1 && at(out[0]) == at(out[out.len() - 1]) {
            out.pop();
        }
        let n = out.len();
        if n < 3 {
            return Vec::new();
        }
        let is_plain = n <= MOST_SIDES && (1..n).all(|i| out[..i].iter().all(|&v| at(v) != at(out[i])));
        if n > FEW_SIDES || !is_plain {
            self.effort = self.effort.saturating_add((n as u64).saturating_pow(3));
        }
        let is_quick = self.effort <= MOST_EFFORT;
        if is_plain && (is_quick || n <= FEW_SIDES) {
            return vec![out];
        }
        let mesh = Mesh { positions: out.iter().map(|&v| at(v)).collect(), ..Mesh::default() };
        let verts: Vec<u32> = (0..n as u32).collect();
        if is_quick {
            return triangulate(&mesh, &verts).iter().map(|t| t.map(|i| out[i as usize]).to_vec()).collect();
        }
        let normal = mesh.area_vector(&verts);
        let is_left = |i: usize| {
            let [a, b, c] = [i, (i + 1) % n, (i + 2) % n].map(|i| mesh.positions[i]);
            (b - a).cross(c - b).dot(normal) >= 0.0
        };
        self.is_rough |= !(0..n).all(is_left);
        (1..n - 1).map(|i| vec![out[0], out[i], out[i + 1]]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(faces: &[Vec<u32>], positions: &[Vec3]) -> f32 {
        let one = |f: &Vec<u32>| {
            let p = |i: usize| positions[f[i] as usize];
            (1..f.len() - 1).map(|i| (p(i) - p(0)).cross(p(i + 1) - p(0))).sum::<Vec3>().length() * 0.5
        };
        faces.iter().map(one).sum()
    }

    #[test]
    fn windows_stay_open() {
        // A wall with a window, joined by a line that is walked twice.
        let points = [(0, 0), (4, 0), (4, 4), (0, 4), (1, 1), (1, 3), (3, 3), (3, 1)];
        let points = points.map(|(x, y)| Vec3::new(x as f32, y as f32, 0.0));
        let faces = Cutter::default().cut(&[0, 1, 2, 3, 0, 4, 5, 6, 7, 4], &points);
        assert!(faces.len() > 1);
        assert!((area(&faces, &points) - 12.0).abs() < 1e-4, "{faces:?}");
    }

    #[test]
    fn large_outlines_keep_their_dents() {
        let points: Vec<Vec3> = (0..300)
            .map(|i| {
                let far = if i % 2 == 0 { 1.0 } else { 0.7 };
                let (y, x) = (i as f32 / 300.0 * std::f32::consts::TAU).sin_cos();
                Vec3::new(x, y, 0.0) * far
            })
            .collect();
        let corners: Vec<u32> = (0..300).collect();
        let wanted = area(std::slice::from_ref(&corners), &points);
        let mut cutter = Cutter::default();
        let faces = cutter.cut(&corners, &points);
        assert_eq!(faces.len(), 298);
        assert!((area(&faces, &points) - wanted).abs() < 1e-3);
        // Far too many of them must not take forever.
        cutter.effort = MOST_EFFORT;
        assert_eq!(cutter.cut(&corners, &points).len(), 298);
        assert!(cutter.is_rough);
    }
}
