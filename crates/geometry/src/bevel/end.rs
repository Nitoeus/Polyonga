//! The place where a rounded edge ends at a corner whose other edges stay sharp.

use super::fan::Fan;
use super::patch;
use super::widths::Widths;
use crate::mesh::{Face, Mesh};
use glam::Vec3;

pub struct End {
    pub edge: usize,
    /// Vertices across the edge.
    pub profile: Vec<u32>,
    /// New vertices of each face at the corner.
    pub corners: Vec<(usize, Vec<u32>)>,
    /// Closes the gap when more than one face lies opposite to the edge.
    pub cap: Vec<Face>,
}

pub fn close(mesh: &Mesh, fan: &Fan, widths: &Widths, rounds: usize, positions: &mut Vec<Vec3>) -> End {
    let [first, between, last] = &fan.sectors[..] else { unreachable!("an end has three sectors") };
    let mut add = |p: Vec3| {
        positions.push(p);
        (positions.len() - 1) as u32
    };
    let after = add(fan.point(mesh, first, widths));
    let before = add(fan.point(mesh, last, widths));
    let v = fan.vertex;
    let profile = patch::line(before, mesh.positions[v as usize], after, rounds, positions);
    let mut corners = vec![(first.faces[0], vec![after]), (last.faces[0], vec![before])];
    let mut cap = Vec::new();
    if let [face] = between.faces[..] {
        corners.push((face, profile.clone()));
    } else {
        let slot = mesh.faces[between.faces[0]].slot;
        corners.push((between.faces[0], vec![v, after]));
        corners.push((between.faces[between.faces.len() - 1], vec![before, v]));
        cap = profile.windows(2).map(|w| Face::new([v, w[0], w[1]], slot)).collect();
    }
    End { edge: last.end.unwrap_or_default(), profile, corners, cap }
}
