//! Finds settings that shade a mesh like normals from another program.

use crate::mesh::Mesh;
use crate::normals::{DEFAULT_SMOOTH, TOLERANCE};
use glam::Vec3;
use std::collections::HashMap;

/// Normals closer than this are the same, about one degree.
const SAME: f32 = 0.9998;
/// Edges that bend less in degrees look the same either way.
const FLAT: f32 = 1.0;

/// Face and its corners at the start and at the end of an edge. `None` where several faces
/// have the same edge.
type Side = Option<(usize, [usize; 2])>;

/// Where a face looks. Zero for slivers, where rounding decides about it.
fn direction(mesh: &Mesh, face: usize) -> Vec3 {
    let verts = &mesh.faces[face].verts;
    let at = |i: usize| mesh.positions[verts[i % verts.len()] as usize];
    let longest = (0..verts.len()).map(|i| at(i).distance_squared(at(i + 1))).fold(0.0, f32::max);
    let area = mesh.area_vector(verts);
    if area.length() > longest * 1e-3 { area.normalize_or_zero() } else { Vec3::ZERO }
}

/// Returns the largest angle in degrees that has to be blended, 0 for flat meshes, and
/// marks the edges below it that stay sharp. `normals` has one for every corner, one face
/// after the other.
pub fn adopt(mesh: &mut Mesh, normals: &[Vec3]) -> f32 {
    let mut sides: HashMap<(u32, u32), Side> = HashMap::new();
    let mut start = 0;
    for (f, face) in mesh.faces.iter().enumerate() {
        let count = face.verts.len();
        for i in 0..count {
            let j = (i + 1) % count;
            let side = Some((f, [start + i, start + j]));
            sides.entry((face.verts[i], face.verts[j])).and_modify(|s| *s = None).or_insert(side);
        }
        start += count;
    }
    if start != normals.len() {
        return 0.0;
    }
    let sides_of: Vec<Vec3> = (0..mesh.faces.len()).map(|f| direction(mesh, f)).collect();
    let same = |a: usize, b: usize| normals[a].normalize_or_zero().dot(normals[b].normalize_or_zero()) > SAME;
    let (mut smooth, mut sharp) = (0.0_f32, Vec::new());
    for (&(a, b), side) in sides.iter().filter(|((a, b), _)| a < b) {
        let (Some(one), Some(Some(other))) = (side, sides.get(&(b, a))) else { continue };
        let (n, m) = (sides_of[one.0], sides_of[other.0]);
        if n == Vec3::ZERO || m == Vec3::ZERO {
            continue;
        }
        let bend = n.dot(m).clamp(-1.0, 1.0).acos().to_degrees();
        if same(one.1[0], other.1[1]) && same(one.1[1], other.1[0]) {
            smooth = smooth.max(bend);
        } else if bend > TOLERANCE {
            sharp.push(((a, b), bend));
        }
    }
    if smooth < FLAT {
        return 0.0;
    }
    let is_usual = smooth <= DEFAULT_SMOOTH && sharp.iter().all(|s| s.1 > DEFAULT_SMOOTH + TOLERANCE);
    let angle = if is_usual { DEFAULT_SMOOTH } else { smooth.ceil().min(180.0) };
    mesh.sharp.extend(sharp.into_iter().filter(|s| s.1 <= angle + TOLERANCE * 2.0).map(|s| s.0));
    angle
}
