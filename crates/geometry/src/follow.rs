//! Movements of the points of a mesh, passed on to a surface with other faces.

use crate::Mesh;
use crate::bvh::Bvh;
use crate::field::closest;
use crate::rig::carry::{inside, is_flat};
use crate::triangulate::each_triangle;
use glam::Vec3;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// A place that two points only have in common when they are exactly there.
type Place = [u32; 3];

fn place(p: Vec3) -> Place {
    // Zero can have a sign.
    (p + Vec3::ZERO).to_array().map(f32::to_bits)
}

/// Places of the points that share a face with each of some points.
fn around(mesh: &Mesh, is_wanted: impl Fn(Place) -> bool) -> HashMap<usize, HashSet<Place>> {
    let mut out: HashMap<usize, HashSet<Place>> = HashMap::new();
    for face in &mesh.faces {
        let places: Vec<Place> = face.verts.iter().map(|&v| place(mesh.positions[v as usize])).collect();
        for (i, &v) in face.verts.iter().enumerate().filter(|(i, _)| is_wanted(places[*i])) {
            let others = places.iter().enumerate().filter(|(j, _)| *j != i);
            out.entry(v as usize).or_default().extend(others.map(|(_, p)| *p));
        }
    }
    out
}

/// Finds the points of an old mesh that are still in the same place.
struct Known {
    places: HashMap<Place, Vec<usize>>,
    /// Several points can be in one place, such as closed lips. What is around them tells them
    /// apart, both of the old mesh and of the new one.
    around: Option<[HashMap<usize, HashSet<Place>>; 2]>,
    used: HashMap<usize, usize>,
}

impl Known {
    fn new(old: &Mesh, new: &Mesh) -> Self {
        let mut places: HashMap<Place, Vec<usize>> = HashMap::with_capacity(old.positions.len());
        for (v, &p) in old.positions.iter().enumerate() {
            places.entry(place(p)).or_default().push(v);
        }
        let is_shared = |p: Place| places.get(&p).is_some_and(|here| here.len() > 1);
        let has_shared = places.values().any(|here| here.len() > 1);
        let around = has_shared.then(|| [old, new].map(|mesh| around(mesh, is_shared)));
        Self { places, around, used: HashMap::new() }
    }

    /// The old point that a new one was.
    fn find(&mut self, v: usize, p: Vec3) -> Option<usize> {
        let here = self.places.get(&place(p))?;
        let Some([old, new]) = self.around.as_ref().filter(|_| here.len() > 1) else { return here.first().copied() };
        let same = |o: usize| match (old.get(&o), new.get(&v)) {
            (Some(a), Some(b)) => a.intersection(b).count(),
            _ => 0,
        };
        // Without any difference they keep their order.
        let rank = |&(i, &o): &(usize, &usize)| (same(o), Reverse(self.used.get(&o).copied()), Reverse(i));
        let (_, &best) = here.iter().enumerate().max_by_key(rank)?;
        *self.used.entry(best).or_default() += 1;
        Some(best)
    }
}

/// Points of the old mesh that a new one follows, and how much.
pub(crate) type Source = [(usize, f32); 3];

/// A place in a triangle of the old mesh.
fn source(verts: [u32; 3], corners: [Vec3; 3], point: Vec3) -> Source {
    let shares = inside(corners, point).map(|s| s.max(0.0));
    let sum: f32 = shares.iter().sum();
    std::array::from_fn(|i| (verts[i] as usize, shares[i] / sum))
}

fn mixed(lists: &[&[Vec3]], sources: &[Source]) -> Vec<Vec<Vec3>> {
    let one = |moves: &&[Vec3]| {
        let mix = |from: &Source| {
            from.iter().filter(|f| f.1 > 0.0).filter_map(|&(v, share)| Some(*moves.get(v)? * share)).sum()
        };
        sources.iter().map(mix).collect()
    };
    lists.iter().map(one).collect()
}

/// What the points of a mesh follow whose points were merged. `into` tells which new point every
/// old one is a part of, so that the lips of a mouth never follow each other.
pub(crate) fn merged(old: &Mesh, new: &Mesh, into: &[u32]) -> Vec<Source> {
    let mut best: Vec<(f32, Source)> = vec![(f32::INFINITY, [(0, 0.0); 3]); new.positions.len()];
    // Points that stayed where they were follow themselves.
    for (v, (p, &place)) in old.positions.iter().zip(into).enumerate() {
        let Some(&point) = new.positions.get(place as usize) else { continue };
        let distance = p.distance_squared(point);
        if distance < best[place as usize].0 {
            best[place as usize] = (distance, [(v, 1.0), (v, 0.0), (v, 0.0)]);
        }
    }
    for face in &old.faces {
        each_triangle(old, &face.verts, |verts| {
            let corners = verts.map(|v| old.positions[v as usize]);
            if is_flat(corners) {
                return;
            }
            for place in verts.map(|v| into[v as usize] as usize) {
                let Some(&point) = new.positions.get(place) else { continue };
                let near = closest(point, corners);
                let distance = near.distance_squared(point);
                if distance < best[place].0 {
                    best[place] = (distance, source(verts, corners, near));
                }
            }
        });
    }
    best.into_iter().map(|b| b.1).collect()
}

/// The same as [`follow`] for a mesh whose points were merged, see [`merged`].
pub fn follow_merged(old: &Mesh, lists: &[&[Vec3]], new: &Mesh, into: &[u32]) -> Vec<Vec<Vec3>> {
    mixed(lists, &merged(old, new, into))
}

/// How the points of a new surface move when those of the old one do. Points that are still in
/// the same place keep their movement, and the others take that of the closest place. Every
/// list has one movement for each point of the old mesh.
pub fn follow(old: &Mesh, lists: &[&[Vec3]], new: &Mesh) -> Vec<Vec<Vec3>> {
    let mut known = Known::new(old, new);
    let mut tree = None;
    let mut guess = None;
    let mut find = |(v, &point): (usize, &Vec3)| -> Source {
        if let Some(v) = known.find(v, point) {
            return [(v, 1.0), (v, 0.0), (v, 0.0)];
        }
        let tree = tree.get_or_insert_with(|| Bvh::new(old));
        let Some(near) = tree.nearest(point, guess, |_| 0.0) else { return [(0, 0.0); 3] };
        guess = Some(near.slot);
        let (verts, corners) = tree.triangle(near.slot);
        source(verts, corners, near.point)
    };
    let sources: Vec<Source> = new.positions.iter().enumerate().map(&mut find).collect();
    mixed(lists, &sources)
}
