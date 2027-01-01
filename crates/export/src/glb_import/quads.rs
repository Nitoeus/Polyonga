//! Files only have triangles. Flat pairs of them that follow each other were one face with
//! four corners in most programs, which is easier to edit and looks better when smooth.

use super::morph::Form;
use glam::{Vec2, Vec3};
use polyonga_core::geometry::Mesh;
use polyonga_core::geometry::triangulate::triangulate;

/// Smallest difference in direction that keeps triangles apart, about a quarter of a degree.
const FLAT: f32 = 0.99999;
/// The same for what shape keys do, about two and a half degrees.
const FOLD: f32 = 0.999;
/// Corners that are nearly straight belong to larger shapes.
const STRAIGHT: f32 = 0.02;

/// What a corner of a triangle has besides its point.
#[derive(Clone, Copy)]
struct Corner {
    vertex: u32,
    place: Vec2,
    normal: Vec3,
}

impl Corner {
    fn is_same(&self, other: &Self) -> bool {
        let is_smooth = self.normal.normalize_or_zero().dot(other.normal.normalize_or_zero()) > 0.9998;
        self.vertex == other.vertex && self.place.distance_squared(other.place) < 1e-10 && is_smooth
    }
}

/// `layout` and `normals` have three entries for every triangle and change with the mesh.
pub fn join(mesh: &mut Mesh, layout: &mut Vec<Vec2>, normals: &mut Vec<Vec3>, forms: &[Form]) {
    let corner = |i: usize| Corner { vertex: mesh.faces[i / 3].verts[i % 3], place: layout[i], normal: normals[i] };
    let triangles: Vec<[Corner; 3]> =
        (0..mesh.faces.len()).map(|f| [corner(f * 3), corner(f * 3 + 1), corner(f * 3 + 2)]).collect();
    let mut faces: Vec<(Vec<Corner>, u16)> = Vec::with_capacity(triangles.len());
    let mut i = 0;
    while i < triangles.len() {
        let slot = mesh.faces[i].slot;
        let next = triangles.get(i + 1).filter(|_| mesh.faces[i + 1].slot == slot);
        let quad = next.and_then(|next| pair(mesh, triangles[i], *next));
        let quad = quad.filter(|q| !forms.iter().any(|f| is_folded(mesh, &f.moves, q.map(|c| c.vertex))));
        i += if quad.is_some() { 2 } else { 1 };
        faces.push((quad.map_or_else(|| triangles[i - 1].to_vec(), |q| q.to_vec()), slot));
    }
    mesh.faces.clear();
    layout.clear();
    normals.clear();
    for (corners, slot) in faces {
        layout.extend(corners.iter().map(|c| c.place));
        normals.extend(corners.iter().map(|c| c.normal));
        mesh.push_face(corners.iter().map(|c| c.vertex).collect::<Vec<_>>(), slot);
    }
}

/// Whether a shape key bends a face with four corners between the first and the third one.
fn is_folded(mesh: &Mesh, moves: &[Vec3], verts: [u32; 4]) -> bool {
    let ways = verts.map(|v| moves[v as usize]);
    if ways.iter().all(|w| *w == ways[0]) {
        return false;
    }
    let [a, b, c, d] = verts.map(|v| mesh.positions[v as usize] + moves[v as usize]);
    let longest = [b - a, c - b, d - c, a - d, c - a].iter().map(|s| s.length_squared()).fold(0.0, f32::max);
    let sides = [(b - a).cross(c - a), (c - a).cross(d - a)];
    // Slivers look nowhere.
    sides.iter().all(|s| s.length() > longest * 1e-3) && sides[0].normalize().dot(sides[1].normalize()) < FOLD
}

fn pair(mesh: &Mesh, one: [Corner; 3], other: [Corner; 3]) -> Option<[Corner; 4]> {
    let turns = |[a, b, c]: [Corner; 3]| [[a, b, c], [b, c, a], [c, a, b]];
    let fits = |[a, b, c]: [Corner; 3]| {
        let [_, _, d] = turns(other).into_iter().find(|t| t[0].is_same(&a) && t[1].is_same(&c))?;
        Some([a, b, c, d])
    };
    let quad = turns(one).into_iter().find_map(fits)?;
    let verts = quad.map(|c| c.vertex);
    let at = verts.map(|v| mesh.positions[v as usize]);
    let side = |i: usize| (at[(i + 1) % 4] - at[i % 4]).normalize_or_zero();
    let up = |t: [Corner; 3]| mesh.area_vector(&t.map(|c| c.vertex)).normalize_or_zero();
    let normal = up(one);
    let is_convex = (0..4).all(|i| side(i).cross(side(i + 1)).dot(normal) > STRAIGHT);
    if normal.dot(up(other)) < FLAT || !is_convex {
        return None;
    }
    // Bones and exports have to find the same two triangles again. Where both ways to cut
    // are equally good, it depends on the first corner.
    let from = |i: usize| [quad[i], quad[(i + 1) % 4], quad[(i + 2) % 4], quad[(i + 3) % 4]];
    let is_kept = |q: &[Corner; 4]| {
        let cut = triangulate(mesh, &q.map(|c| c.vertex));
        cut.iter().all(|t| t.contains(&verts[0]) && t.contains(&verts[2]))
    };
    (0..4).map(from).find(is_kept)
}
