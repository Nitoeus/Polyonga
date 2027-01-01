//! Moving rows of edges along the faces beside them.

use crate::mesh::Mesh;
use crate::sharp::edge_key;
use crate::topology::EdgeMap;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Closest that a row gets to its neighbors, as a part of the way.
pub const MAX_SLIDE: f32 = 0.95;

const CROSSING: &str = "the edges have to form rows that do not cross";
const NO_WAY: &str = "edges only slide on faces with four corners";

/// The middle of an edge and how far it can go.
#[derive(Clone, Copy, Debug)]
pub struct SlideWay {
    pub base: Vec3,
    /// All the way to the lower side, if there is one.
    pub low: Option<Vec3>,
    pub high: Option<Vec3>,
}

/// Edges in one line. The second side is the one with the higher coordinates.
struct Row {
    /// Every vertex with its neighbor on either side.
    ends: BTreeMap<u32, [u32; 2]>,
    is_open: [bool; 2],
}

/// How far the first edge of `edges` can slide while all of them move.
pub fn slide_way(mesh: &Mesh, edges: &[(u32, u32)]) -> Result<SlideWay, String> {
    let rows = rows(mesh, edges)?;
    let &(a, b) = edges.first().ok_or(NO_WAY)?;
    let row = rows.iter().find(|r| r.ends.contains_key(&a) && r.ends.contains_key(&b)).ok_or(NO_WAY)?;
    let at = |v: u32| mesh.positions[v as usize];
    let base = (at(a) + at(b)) * 0.5;
    let way = |side: usize| {
        let is_open = rows.iter().all(|r| r.is_open[side]);
        is_open.then(|| (at(row.ends[&a][side]) + at(row.ends[&b][side])) * 0.5 - base)
    };
    let way = SlideWay { base, low: way(0), high: way(1) };
    if way.low.is_none() && way.high.is_none() { Err(NO_WAY.into()) } else { Ok(way) }
}

/// `position` is the part of the way to the next edges: up to 1 toward higher coordinates,
/// down to -1 toward lower ones.
pub(super) fn slide(mesh: &mut Mesh, edges: &[(u32, u32)], position: f32) -> Result<(), String> {
    let rows = rows(mesh, edges)?;
    if position == 0.0 {
        return Ok(());
    }
    let side = usize::from(position > 0.0);
    let part = position.abs().min(MAX_SLIDE);
    let mut moved = Vec::new();
    for row in &rows {
        if !row.is_open[side] {
            return Err("the edges cannot slide to this side".into());
        }
        let place = |(&v, ends): (&u32, &[u32; 2])| {
            (v, mesh.positions[v as usize].lerp(mesh.positions[ends[side] as usize], part))
        };
        moved.extend(row.ends.iter().map(place));
    }
    moved.into_iter().for_each(|(v, p)| mesh.positions[v as usize] = p);
    Ok(())
}

fn rows(mesh: &Mesh, edges: &[(u32, u32)]) -> Result<Vec<Row>, String> {
    let mut neighbors: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (a, b) in edges.iter().map(|&(a, b)| edge_key(a, b)).collect::<BTreeSet<_>>() {
        neighbors.entry(a).or_default().push(b);
        neighbors.entry(b).or_default().push(a);
    }
    if neighbors.values().any(|n| n.len() > 2) {
        return Err(CROSSING.into());
    }
    let map = EdgeMap::new(mesh);
    let mut open: BTreeSet<u32> = neighbors.keys().copied().collect();
    let mut rows = Vec::new();
    // Rows with two ends start at one of them; rings may start anywhere.
    while let Some(start) = open.iter().copied().find(|v| neighbors[v].len() == 1).or_else(|| open.first().copied()) {
        let mut line = vec![start];
        open.remove(&start);
        while let Some(&next) = neighbors[&line[line.len() - 1]].iter().find(|n| open.contains(n)) {
            open.remove(&next);
            line.push(next);
        }
        if line.len() > 2 && neighbors[&start].len() == 2 {
            line.push(start);
        }
        rows.push(row(mesh, &map, &line));
    }
    if rows.is_empty() || rows.iter().any(|r| r.is_open == [false; 2]) { Err(NO_WAY.into()) } else { Ok(rows) }
}

fn row(mesh: &Mesh, map: &EdgeMap, line: &[u32]) -> Row {
    let mut ends: BTreeMap<u32, [u32; 2]> = line.iter().map(|&v| (v, [v; 2])).collect();
    let mut is_open = [true; 2];
    for pair in line.windows(2) {
        // Seen along the line, the first side is on the left.
        for (side, (a, b)) in [(pair[0], pair[1]), (pair[1], pair[0])].into_iter().enumerate() {
            let verts = map.face(a, b).map(|f| &mesh.faces[f].verts[..]);
            let Some(&[p, q, r, s]) = verts else {
                is_open[side] = false;
                continue;
            };
            // Turned so that the face starts with this edge.
            let (after_b, after_a) = match (a, b) {
                e if e == (p, q) => (r, s),
                e if e == (q, r) => (s, p),
                e if e == (r, s) => (p, q),
                _ => (q, r),
            };
            for (v, end) in [(a, after_a), (b, after_b)] {
                let known = &mut ends.get_mut(&v).expect("all of the line is listed")[side];
                // Two ways from one vertex: the row bends around a corner of a face.
                is_open[side] &= (*known == v || *known == end) && !line.contains(&end);
                *known = end;
            }
        }
    }
    let mut row = Row { ends, is_open };
    if is_first_higher(mesh, &row) {
        row.ends.values_mut().for_each(|e| e.reverse());
        row.is_open.reverse();
    }
    row
}

/// Whether the first side has the higher coordinates, or lies outside when a ring lies flat.
fn is_first_higher(mesh: &Mesh, row: &Row) -> bool {
    let at = |v: u32| mesh.positions[v as usize];
    let way = |v: u32, ends: &[u32; 2]| {
        let part = |side: usize| if row.is_open[side] { at(ends[side]) - at(v) } else { Vec3::ZERO };
        part(0) - part(1)
    };
    let sum: Vec3 = row.ends.iter().map(|(&v, ends)| way(v, ends)).sum();
    let length: f32 = row.ends.iter().map(|(&v, ends)| way(v, ends).length()).sum();
    if sum.length() < length * 1e-3 {
        let center = row.ends.keys().map(|&v| at(v)).sum::<Vec3>() / row.ends.len() as f32;
        return row.ends.iter().map(|(&v, ends)| way(v, ends).dot(at(v) - center)).sum::<f32>() > 0.0;
    }
    // Slightly different weights decide between directions that are the same.
    let axis = (sum.abs() * Vec3::new(1.0, 1.002, 1.001)).max_position();
    sum[axis] > 0.0
}
