//! Putting vertices on one line or at equal distances.

use crate::mesh::Mesh;
use crate::modifiers::Axis;
use serde::{Deserialize, Serialize};

/// Where things line up along an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Lowest coordinate: left, bottom or back.
    Start,
    Middle,
    End,
}

impl Place {
    pub const ALL: [Self; 3] = [Self::Start, Self::Middle, Self::End];

    pub fn of(self, low: f32, high: f32) -> f32 {
        match self {
            Self::Start => low,
            Self::Middle => (low + high) * 0.5,
            Self::End => high,
        }
    }
}

pub(super) fn align(mesh: &mut Mesh, verts: &[u32], axis: Axis, place: Place) {
    let i = axis as usize;
    let values = || verts.iter().map(|&v| mesh.positions[v as usize][i]);
    let (low, high) = (values().fold(f32::INFINITY, f32::min), values().fold(f32::NEG_INFINITY, f32::max));
    for &v in verts {
        mesh.positions[v as usize][i] = place.of(low, high);
    }
}

/// Equal steps between the first and the last vertex. Vertices at the same height, such as
/// a ring, stay together.
pub(super) fn spread(mesh: &mut Mesh, verts: &[u32], axis: Axis) -> Result<(), String> {
    let i = axis as usize;
    let mut sorted: Vec<(f32, u32)> = verts.iter().map(|&v| (mesh.positions[v as usize][i], v)).collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (Some(first), Some(last)) = (sorted.first().map(|s| s.0), sorted.last().map(|s| s.0)) else {
        return Err("select something first".into());
    };
    let same = (last - first) * 1e-3;
    let levels: Vec<&[(f32, u32)]> = sorted.chunk_by(|a, b| b.0 - a.0 <= same).collect();
    if levels.len() < 3 {
        return Err("distributing needs at least three different places".into());
    }
    let step = (last - first) / (levels.len() - 1) as f32;
    for (n, level) in levels.iter().enumerate() {
        for &(_, v) in *level {
            mesh.positions[v as usize][i] = first + step * n as f32;
        }
    }
    Ok(())
}
