//! Builds a closed mesh of quads from distances on a grid.

use crate::field::Grid;
use crate::mesh::{Face, Mesh};
use glam::{IVec3, Vec3};
use std::collections::HashMap;

const AXES: [IVec3; 3] = [IVec3::X, IVec3::Y, IVec3::Z];
/// Vertex of each of the 12 edges of a cell. The first four edges run along x, starting at
/// the corners (y, z) = 00, 10, 01, 11; then the same for y and z.
type Corners = [u32; 12];

/// The surface where the values change their sign. `slot` gives the color next to a sample.
pub fn surface(grid: &Grid, values: &mut [f32], slot: impl Fn(usize) -> u16) -> Mesh {
    settle(grid, values);
    let mut mesh = Mesh::default();
    let cells = place_vertices(grid, values, &mut mesh);
    for at in grid.inside(IVec3::ONE, grid.size - 2) {
        let index = grid.index(at);
        for (n, axis) in AXES.into_iter().enumerate() {
            let next = grid.index(at + axis);
            let (from, to) = (values[index] < 0.0, values[next] < 0.0);
            if from == to {
                continue;
            }
            let (v, w) = (AXES[(n + 1) % 3], AXES[(n + 2) % 3]);
            // The edge has another place in each of the four cells around it.
            let around = [(v + w, 3), (w, 2), (IVec3::ZERO, 0), (v, 1)];
            let corner = |(back, place): (IVec3, usize)| cells.get(&grid.index(at - back)).map(|c| c[n * 4 + place]);
            let [Some(a), Some(b), Some(c), Some(d)] = around.map(corner) else { continue };
            let color = slot(if values[index].abs() < values[next].abs() { index } else { next });
            mesh.faces.push(Face::new(if from { [a, b, c, d] } else { [d, c, b, a] }, color));
        }
    }
    mesh
}

/// Fills in samples until no side of a cell has its inside corners only at one diagonal.
/// There the surface could go two ways, which would leave edges with four faces.
fn settle(grid: &Grid, values: &mut [f32]) {
    let filled = -grid.cell * 0.01;
    loop {
        let mut changes = Vec::new();
        for at in grid.inside(IVec3::ZERO, grid.size - 2) {
            for n in 0..3 {
                let (v, w) = (AXES[(n + 1) % 3], AXES[(n + 2) % 3]);
                let corners = [at, at + v, at + v + w, at + w].map(|c| grid.index(c));
                let inside = corners.map(|c| values[c] < 0.0);
                if inside[0] != inside[2] || inside[1] != inside[3] || inside[0] == inside[1] {
                    continue;
                }
                let first = usize::from(inside[0]);
                let (a, b) = (corners[first], corners[first + 2]);
                let nearly = grid.cell * 1e-3;
                // Both when they are alike, or symmetric shapes would become lopsided.
                changes.extend((values[a] <= values[b] + nearly).then_some(a));
                changes.extend((values[b] <= values[a] + nearly).then_some(b));
            }
        }
        if changes.is_empty() {
            return;
        }
        changes.into_iter().for_each(|i| values[i] = filled);
    }
}

/// One vertex for every separate piece of surface inside a cell.
fn place_vertices(grid: &Grid, values: &[f32], mesh: &mut Mesh) -> HashMap<usize, Corners> {
    let mut cells = HashMap::new();
    for at in grid.inside(IVec3::ZERO, grid.size - 2) {
        let corner = |i: usize| at + IVec3::new(i as i32 & 1, i as i32 >> 1 & 1, i as i32 >> 2 & 1);
        let samples: [f32; 8] = std::array::from_fn(|i| values[grid.index(corner(i))]);
        let inside = samples.iter().filter(|v| **v < 0.0).count();
        if inside == 0 || inside == 8 {
            continue;
        }
        let mut crossings: [Option<Vec3>; 12] = [None; 12];
        for (edge, crossing) in crossings.iter_mut().enumerate() {
            let (a, b) = ends(edge);
            if (samples[a] < 0.0) != (samples[b] < 0.0) {
                let t = samples[a] / (samples[a] - samples[b]);
                *crossing = Some(corner(a).as_vec3().lerp(corner(b).as_vec3(), t));
            }
        }
        let mut pieces: [usize; 12] = std::array::from_fn(|i| i);
        for side in SIDES {
            let mut crossed = side.into_iter().filter(|&e| crossings[e].is_some());
            if let (Some(a), Some(b)) = (crossed.next(), crossed.next()) {
                let (a, b) = (pieces[a], pieces[b]);
                pieces.iter_mut().filter(|p| **p == a).for_each(|p| *p = b);
            }
        }
        let mut corners = [u32::MAX; 12];
        for piece in 0..12 {
            let members = (0..12).filter(|&e| pieces[e] == piece && crossings[e].is_some());
            let points: Vec<Vec3> = members.clone().filter_map(|e| crossings[e]).collect();
            if !points.is_empty() {
                let middle = points.iter().sum::<Vec3>() / points.len() as f32;
                let vertex = mesh.push_vertex(grid.origin + middle * grid.cell);
                members.for_each(|e| corners[e] = vertex);
            }
        }
        cells.insert(grid.index(at), corners);
    }
    cells
}

/// Corners at the ends of an edge; bit 0 of a corner is x, bit 1 is y and bit 2 is z.
fn ends(edge: usize) -> (usize, usize) {
    let (axis, place) = (edge / 4, edge % 4);
    let start = (place & 1) << ((axis + 1) % 3) | (place >> 1) << ((axis + 2) % 3);
    (start, start | 1 << axis)
}

/// The four edges around each side of a cell.
const SIDES: [[usize; 4]; 6] = [[4, 5, 8, 10], [6, 7, 9, 11], [0, 2, 8, 9], [1, 3, 10, 11], [0, 1, 4, 6], [2, 3, 5, 7]];
