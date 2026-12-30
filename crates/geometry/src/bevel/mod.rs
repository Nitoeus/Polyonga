//! Rounds sharp edges in one pass: every edge becomes a strip along an arc, and every
//! corner where three or more of them meet becomes a curved patch.

mod classic;
mod end;
mod fan;
mod links;
mod patch;
mod widths;

pub use classic::bevel as classic_bevel;

use crate::mesh::Mesh;
use crate::sharp::edge_key;
use fan::Fan;
use glam::Vec3;
use links::Links;
use std::collections::{HashMap, HashSet};
use widths::Widths;

/// Edges that bend less than this many degrees are treated as flat and stay untouched.
const SHARP_ANGLE: f32 = 20.0;
pub const MAX_ROUNDS: u32 = 8;
const MAX_FACES: usize = 250_000;
const ATTEMPTS: usize = 10;

/// Replaces every sharp edge by `rounds` strips. Each edge gets the full `width` unless it
/// has no room for it, so one short edge does not change the others.
pub fn bevel(mesh: &Mesh, width: f32, rounds: u32) -> Mesh {
    if width.is_nan() || width <= 1e-5 {
        return mesh.clone();
    }
    let links = Links::new(mesh);
    let normals: Vec<Vec3> = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
    round(mesh, &links, &normals, Widths::wanted(&links, &normals, width), rounds)
}

/// Rounds only the given edges, also where they end at a corner of other edges.
pub fn bevel_edges(mesh: &Mesh, edges: &[(u32, u32)], width: f32, rounds: u32) -> Result<Mesh, String> {
    if width <= 1e-5 {
        return Ok(mesh.clone());
    }
    let links = Links::new(mesh);
    let normals: Vec<Vec3> = (0..mesh.faces.len()).map(|f| mesh.face_normal(f)).collect();
    let out = round(mesh, &links, &normals, Widths::only(&links, edges, width), rounds);
    if out.faces.len() == mesh.faces.len() {
        return Err("these edges cannot be rounded; they are open or leave no room".into());
    }
    Ok(out)
}

fn round(mesh: &Mesh, links: &Links, normals: &[Vec3], mut wanted: Widths, rounds: u32) -> Mesh {
    let mut best: Option<(usize, Mesh)> = None;
    for _ in 0..ATTEMPTS {
        let Some((mut widths, fans)) = wanted.fit(mesh, links, normals) else { break };
        let built = build(mesh, links, &widths, &fans, fitting_rounds(mesh, &widths, &fans, rounds));
        // Wide bevels can fold over at concave corners; only the edges there get narrower.
        let folded = built.folded(&fans);
        if best.as_ref().is_none_or(|(count, _)| folded.len() < *count) {
            best = Some((folded.len(), built.mesh));
        }
        if folded.is_empty() {
            break;
        }
        for fan in fans.iter().enumerate().filter(|(i, _)| folded.contains(i)).map(|(_, fan)| fan) {
            widths.narrow(fan.sectors.iter().filter_map(|s| s.end));
        }
        wanted = widths;
    }
    let mut out = best.map_or_else(|| mesh.clone(), |(_, mesh)| mesh);
    out.drop_degenerate();
    out
}

fn fitting_rounds(mesh: &Mesh, widths: &Widths, fans: &[Fan], rounds: u32) -> usize {
    let edges = widths.count();
    let faces = |n: usize| mesh.faces.len() + edges * n + fans.len() * 3 * n * n;
    let limit = MAX_FACES.max(mesh.faces.len() * 4);
    (1..=rounds.clamp(1, MAX_ROUNDS) as usize).rev().find(|&n| faces(n) <= limit).unwrap_or(1)
}

/// What a new face belongs to.
#[derive(Clone, Copy)]
enum Owner {
    Edge(usize),
    Fan(usize),
}

struct Built {
    mesh: Mesh,
    /// Owners of the faces behind the changed original ones.
    owners: Vec<Owner>,
}

/// New vertices across a sharp edge at one of its ends, keyed by that end and the edge.
type Profiles = HashMap<(u32, usize), Vec<u32>>;

fn build(mesh: &Mesh, links: &Links, widths: &Widths, fans: &[Fan], rounds: usize) -> Built {
    let mut out = Mesh { positions: mesh.positions.clone(), ..Mesh::default() };
    let mut profiles = Profiles::new();
    // A corner of a face, and what takes its place.
    let mut moved: HashMap<(usize, u32), Vec<u32>> = HashMap::new();
    let mut patches = Vec::new();
    let mut patch_owners = Vec::new();
    for (i, fan) in fans.iter().enumerate() {
        if fan.is_end {
            let end = end::close(mesh, fan, widths, rounds, &mut out.positions);
            moved.extend(end.corners.into_iter().map(|(f, verts)| ((f, fan.vertex), verts)));
            profiles.insert((fan.vertex, end.edge), end.profile);
            patches.extend(end.cap);
            patch_owners.resize(patches.len(), Owner::Fan(i));
            continue;
        }
        let corners: Vec<u32> = fan.sectors.iter().map(|s| out.push_vertex(fan.point(mesh, s, widths))).collect();
        for (sector, &corner) in fan.sectors.iter().zip(&corners) {
            moved.extend(sector.faces.iter().map(|&f| ((f, fan.vertex), vec![corner])));
        }
        let sides = patch::profiles(mesh, links, fan, &corners, rounds, &mut out);
        if sides.len() >= 3 {
            let slot = mesh.faces[fan.sectors[0].faces[0]].slot;
            patch::fill(mesh, fan, &sides, slot, &mut out.positions, &mut patches);
            patch_owners.resize(patches.len(), Owner::Fan(i));
        }
        for (sector, side) in fan.sectors.iter().zip(sides) {
            if let Some(edge) = sector.end {
                profiles.insert((fan.vertex, edge), side);
            }
        }
    }
    for (f, face) in mesh.faces.iter().enumerate() {
        let at = |v: u32| moved.get(&(f, v)).cloned().unwrap_or_else(|| vec![v]);
        out.push_face(face.verts.iter().flat_map(|&v| at(v)).collect::<Vec<_>>(), face.slot);
        for (a, b) in face.edges() {
            if mesh.sharp.contains(&edge_key(a, b)) && widths.of(links.id(a, b)) <= 0.0 {
                out.sharp.extend(at(a).last().zip(at(b).first()).map(|(&a, &b)| edge_key(a, b)));
            }
        }
    }
    let mut owners = Vec::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        for (a, b) in face.edges() {
            let edge = links.id(a, b);
            if widths.of(edge) <= 0.0 || links.across(a, b).is_none_or(|g| g < f) {
                continue;
            }
            // Seen from outside, the profile at `a` runs towards this face and the one at `b` away from it.
            let at = |v: u32| profiles.get(&(v, edge)).cloned().unwrap_or_else(|| vec![v; rounds + 1]);
            let (mut from, to) = (at(a), at(b));
            from.reverse();
            for i in 0..rounds {
                out.push_face([to[i], from[i], from[i + 1], to[i + 1]], face.slot);
                owners.push(Owner::Edge(edge));
            }
        }
    }
    out.faces.append(&mut patches);
    owners.append(&mut patch_owners);
    Built { mesh: out, owners }
}

impl Built {
    /// Corners where a strip or patch turns back over a neighbor.
    fn folded(&self, fans: &[Fan]) -> HashSet<usize> {
        let faces = &self.mesh.faces;
        let first_new = faces.len() - self.owners.len();
        let normals: Vec<Vec3> = (0..faces.len()).map(|f| self.mesh.face_normal(f)).collect();
        let mut ends: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, fan) in fans.iter().enumerate() {
            fan.sectors.iter().filter_map(|s| s.end).for_each(|edge| ends.entry(edge).or_default().push(i));
        }
        let mut folded = HashSet::new();
        let mut mark = |face: usize| match face.checked_sub(first_new).map(|i| self.owners[i]) {
            Some(Owner::Edge(edge)) => folded.extend(ends.get(&edge).into_iter().flatten().copied()),
            Some(Owner::Fan(i)) => {
                folded.insert(i);
            }
            None => {}
        };
        for (_, f, g) in Links::new(&self.mesh).pairs() {
            if normals[f].dot(normals[g]) < -0.2 {
                mark(f);
                mark(g);
            }
        }
        for (f, face) in faces.iter().enumerate().skip(first_new) {
            let [a, b, c, d] = face.verts[..] else { continue };
            let halves = [[a, b, c], [a, c, d], [a, b, d], [b, c, d]];
            if halves.iter().any(|t| self.mesh.area_vector(t).dot(normals[f]) < 0.0) {
                mark(f);
            }
        }
        folded
    }
}
