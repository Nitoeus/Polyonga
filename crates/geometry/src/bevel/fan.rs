use super::links::Links;
use super::widths::Widths;
use crate::mesh::Mesh;
use glam::Vec3;
use std::collections::HashSet;
use std::f32::consts::TAU;

/// Neighboring faces around a vertex with no sharp edge between them. They share one new corner.
pub struct Sector {
    pub faces: Vec<usize>,
    pub normal: Vec3,
    /// Sharp edges on both sides; an open mesh has none at its border.
    pub start: Option<usize>,
    pub end: Option<usize>,
    /// Movement of the corner per unit of width of the two edges.
    pub by_start: Vec3,
    pub by_end: Vec3,
    /// The two edges nearly form a line.
    pub is_straight: bool,
}

/// The sectors around one vertex, in the order of its faces.
pub struct Fan {
    pub vertex: u32,
    pub is_closed: bool,
    /// One edge ends here: at its two faces, with the other faces as one sector between them.
    pub is_end: bool,
    pub sectors: Vec<Sector>,
}

/// A face at the vertex, with the vertices before and after it.
#[derive(Clone, Copy)]
struct Corner {
    face: usize,
    prev: u32,
    next: u32,
}

impl Fan {
    pub fn point(&self, mesh: &Mesh, sector: &Sector, widths: &Widths) -> Vec3 {
        let width = |edge: Option<usize>| edge.map_or(0.0, |e| widths.of(e));
        mesh.positions[self.vertex as usize] + sector.by_start * width(sector.start) + sector.by_end * width(sector.end)
    }

    /// Every vertex that sharp edges run through. Edges that end at a vertex fade out there.
    pub fn all(mesh: &Mesh, links: &Links, normals: &[Vec3], tangled: &[bool], widths: &Widths) -> Vec<Self> {
        let mut touched = vec![false; mesh.positions.len()];
        for face in &mesh.faces {
            for (a, b) in face.edges() {
                if widths.of(links.id(a, b)) > 0.0 {
                    touched[a as usize] = true;
                    touched[b as usize] = true;
                }
            }
        }
        let mut visited = HashSet::new();
        let mut fans = Vec::new();
        for (f, face) in mesh.faces.iter().enumerate() {
            for &v in &face.verts {
                if !touched[v as usize] || tangled[v as usize] || visited.contains(&(f, v)) {
                    continue;
                }
                let (ring, is_closed) = ring(mesh, links, f, v);
                visited.extend(ring.iter().map(|c| (c.face, v)));
                fans.extend(Self::new(mesh, links, normals, widths, v, ring, is_closed));
            }
        }
        fans
    }

    fn new(
        mesh: &Mesh,
        links: &Links,
        normals: &[Vec3],
        widths: &Widths,
        vertex: u32,
        mut ring: Vec<Corner>,
        is_closed: bool,
    ) -> Option<Self> {
        let sharp = |other: u32| Some(links.id(vertex, other)).filter(|&e| widths.of(e) > 0.0);
        if is_closed {
            let first = ring.iter().position(|c| sharp(c.next).is_some())?;
            ring.rotate_left(first);
        }
        let mut groups: Vec<Vec<Corner>> = vec![Vec::new()];
        for &corner in &ring {
            groups.last_mut()?.push(corner);
            if sharp(corner.prev).is_some() {
                groups.push(Vec::new());
            }
        }
        if groups.last().is_some_and(Vec::is_empty) {
            groups.pop();
        }
        let is_end = is_closed && groups.len() == 1 && ring.len() > 2 && widths.has_ends();
        if is_end {
            groups = vec![vec![ring[0]], ring[1..ring.len() - 1].to_vec(), vec![ring[ring.len() - 1]]];
        }
        // An edge needs to run through; at an open border it may also end.
        if !is_end && if is_closed { groups.len() < 2 } else { groups.len() != 2 } {
            return None;
        }
        let sectors = groups
            .iter()
            .map(|group| {
                let (start, end) = (sharp(group[0].next), sharp(group[group.len() - 1].prev));
                let (by_start, by_end) = movement(mesh, normals, vertex, group, start.is_some(), end.is_some());
                Sector {
                    faces: group.iter().map(|c| c.face).collect(),
                    normal: group.iter().map(|c| normals[c.face]).sum::<Vec3>().normalize_or_zero(),
                    start,
                    end,
                    by_start,
                    by_end,
                    is_straight: is_straight(mesh, vertex, group),
                }
            })
            .collect();
        Some(Self { vertex, is_closed, is_end, sectors })
    }
}

fn is_straight(mesh: &Mesh, v: u32, group: &[Corner]) -> bool {
    let towards = |other: u32| (mesh.positions[other as usize] - mesh.positions[v as usize]).normalize_or_zero();
    towards(group[0].next).dot(towards(group[group.len() - 1].prev)) < -0.7
}

fn corner(mesh: &Mesh, face: usize, v: u32) -> Corner {
    let verts = &mesh.faces[face].verts;
    let n = verts.len();
    let i = verts.iter().position(|&x| x == v).unwrap_or(0);
    Corner { face, prev: verts[(i + n - 1) % n], next: verts[(i + 1) % n] }
}

/// Walks the faces around a vertex and returns whether they close.
fn ring(mesh: &Mesh, links: &Links, face: usize, v: u32) -> (Vec<Corner>, bool) {
    let first = corner(mesh, face, v);
    let mut ring = vec![first];
    let mut current = first;
    while let Some(next) = links.across(current.prev, v) {
        if next == face {
            return (ring, true);
        }
        current = corner(mesh, next, v);
        ring.push(current);
    }
    current = first;
    while let Some(before) = links.across(v, current.next) {
        current = corner(mesh, before, v);
        ring.insert(0, current);
    }
    (ring, false)
}

/// Finds the point that keeps its distance to the sharp edges on both sides, as movement
/// per unit of width of the first and of the last edge.
fn movement(mesh: &Mesh, normals: &[Vec3], v: u32, group: &[Corner], start: bool, end: bool) -> (Vec3, Vec3) {
    let origin = mesh.positions[v as usize];
    let towards = |other: u32| (mesh.positions[other as usize] - origin).normalize_or_zero();
    let first = towards(group[0].next);
    let last = towards(group[group.len() - 1].prev);
    let angle = |c: &Corner| {
        let (ahead, back) = (towards(c.next), towards(c.prev));
        ahead.cross(back).dot(normals[c.face]).atan2(ahead.dot(back)).rem_euclid(TAU)
    };
    let slide = |angle: f32| 1.0 / angle.sin().abs().max(0.3);
    let total: f32 = group.iter().map(angle).sum();
    match (start, end) {
        (true, false) => (last * slide(total), Vec3::ZERO),
        (false, true) => (Vec3::ZERO, first * slide(total)),
        (false, false) => (Vec3::ZERO, Vec3::ZERO),
        (true, true) if group.len() == 1 => {
            let normal = normals[group[0].face];
            let sin = first.cross(last).dot(normal);
            if sin.abs() < 1e-3 {
                let inwards = normal.cross(first).normalize_or_zero() * 0.5;
                return (inwards, inwards);
            }
            (last / sin, first / sin)
        }
        (true, true) => {
            // The flat edge nearest to the middle keeps its direction, so its faces stay flat.
            let mut sum = 0.0;
            let mut best = (f32::MAX, first, 0.0);
            for c in &group[..group.len() - 1] {
                sum += angle(c);
                let off = (sum - total / 2.0).abs();
                if off < best.0 {
                    best = (off, towards(c.prev), sum);
                }
            }
            let (_, along, at) = best;
            (along * slide(at) * 0.5, along * slide(total - at) * 0.5)
        }
    }
}
