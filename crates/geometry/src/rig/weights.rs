//! Decides how much every bone moves every point.

use super::shells::{Shell, shells};
use super::{Segment, Solid};
use crate::{Bounds, Mesh};
use glam::Vec3;

/// Game engines read this many bones for each point.
pub const MAX_BONES: usize = 4;

/// Bones of a point with their shares. Unused places have a share of zero.
pub type Influences = [(u16, f32); MAX_BONES];

/// Cells along the longest side of a part.
const RESOLUTION: usize = 48;
/// Places along a bone that are looked at.
const SAMPLES: usize = 24;
/// Shares below this are left out.
const SMALLEST: f32 = 0.04;
/// A bone counts for a part when this much of either one overlaps with the other.
const OVERLAP: f32 = 0.25;
/// The same for bones that only begin in the part, like the thigh in a separate body.
const LEAVING: f32 = 0.6;

/// The bones of every point of a mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weights(pub Vec<Influences>);

pub(super) fn share_of(shares: &Influences, bone: u16) -> f32 {
    shares.iter().filter(|s| s.0 == bone).map(|s| s.1).sum()
}

pub(super) fn single(bone: usize) -> Influences {
    let mut out = [(0, 0.0); MAX_BONES];
    out[0] = (bone as u16, 1.0);
    out
}

/// Keeps the largest shares and makes them sum up to one. Those below a part of all are
/// left out.
pub(super) fn normalize(mut shares: Vec<(u16, f32)>, smallest: f32) -> Influences {
    let all: f32 = shares.iter().map(|s| s.1).sum();
    shares.retain(|s| s.1 > all * smallest);
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    shares.truncate(MAX_BONES);
    let kept: f32 = shares.iter().map(|s| s.1).sum();
    let mut out = [(0, 0.0); MAX_BONES];
    for (slot, (bone, share)) in out.iter_mut().zip(shares) {
        *slot = (bone, share / kept);
    }
    out
}

impl Weights {
    /// How much a bone moves a point, from 0 to 1.
    pub fn share(&self, point: usize, bone: u16) -> f32 {
        share_of(&self.0[point], bone)
    }

    /// Everything follows one bone.
    pub fn rigid(points: usize, bone: usize) -> Self {
        Self(vec![single(bone); points])
    }

    /// `mesh` and `bones` have to be in the same space.
    pub fn auto(mesh: &Mesh, bones: &[Segment]) -> Self {
        let mut out = Self::rigid(mesh.positions.len(), 0);
        if bones.len() > 1 {
            for shell in shells(mesh) {
                out.bind(mesh, &shell, bones);
            }
        }
        out
    }

    fn bind(&mut self, mesh: &Mesh, shell: &Shell, bones: &[Segment]) {
        let bounds = Bounds::from_points(shell.verts.iter().map(|&v| mesh.positions[v as usize]));
        let is_near =
            |b: &Segment| b.head.min(b.tail).cmple(bounds.max).all() && b.head.max(b.tail).cmpge(bounds.min).all();
        let mut wanted = Vec::new();
        let mut solid = None;
        if !shell.triangles.is_empty() && bones.iter().any(is_near) {
            let filled = Solid::new(&mesh.positions, &shell.triangles, RESOLUTION);
            let long = bounds.size().max_element();
            let inside = |bone: &Segment| {
                let hits = samples(bone).filter(|&p| filled.contains(p)).count();
                hits as f32 / SAMPLES as f32 * bone.length()
            };
            let overlaps: Vec<f32> = bones.iter().map(inside).collect();
            let counts = |(i, &length): (usize, &f32)| {
                let leaves = filled.contains(bones[i].head) && !filled.contains(bones[i].tail);
                let needed = if leaves { LEAVING } else { OVERLAP };
                (length > 0.0 && (length >= bones[i].length() * needed || length >= long * OVERLAP)).then_some(i)
            };
            wanted = overlaps.iter().enumerate().filter_map(counts).collect();
            solid = Some(filled);
        }
        match (&wanted[..], solid) {
            // Things like eyes and buttons go with the bone next to them.
            ([], _) => self.follow(shell, closest(bones, bounds.center())),
            (&[only], _) => self.follow(shell, only),
            (_, Some(solid)) => self.blend(mesh, shell, bones, &wanted, &solid),
            (_, None) => {}
        }
    }

    fn follow(&mut self, shell: &Shell, bone: usize) {
        for &v in &shell.verts {
            self.0[v as usize] = single(bone);
        }
    }

    /// Shares fall with the length of the way through the inside, so that a leg does not
    /// move the other one.
    fn blend(&mut self, mesh: &Mesh, shell: &Shell, bones: &[Segment], wanted: &[usize], solid: &Solid) {
        let ways = |i: &usize| solid.ways(samples(&bones[*i]));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(6));
        let maps: Vec<Vec<f32>> = std::thread::scope(|scope| {
            let parts = wanted.chunks(wanted.len().div_ceil(threads));
            let parts: Vec<_> = parts.map(|p| scope.spawn(move || p.iter().map(ways).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().expect("measuring ways does not fail")).collect()
        });
        for &v in &shell.verts {
            let point = mesh.positions[v as usize];
            let share = |(map, &bone): (&Vec<f32>, &usize)| {
                let way = solid.value(map, point);
                let straight = bones[bone].distance(point).max(solid.cell * 0.25);
                // The cells only tell whether there is a detour; the line itself is exact.
                let length = straight * (way / (straight + solid.cell * 2.0) / 1.12).max(1.0);
                way.is_finite().then(|| (bone as u16, length.powi(-4)))
            };
            let shares: Vec<_> = maps.iter().zip(wanted).filter_map(share).collect();
            self.0[v as usize] =
                if shares.is_empty() { single(closest(bones, point)) } else { normalize(shares, SMALLEST) };
        }
    }
}

fn samples(bone: &Segment) -> impl Iterator<Item = Vec3> {
    let bone = *bone;
    (0..SAMPLES).map(move |i| bone.at((i as f32 + 0.5) / SAMPLES as f32))
}

fn closest(bones: &[Segment], point: Vec3) -> usize {
    let distance = |b: &Segment| b.distance(point);
    (0..bones.len()).min_by(|&a, &b| distance(&bones[a]).total_cmp(&distance(&bones[b]))).unwrap_or(0)
}
