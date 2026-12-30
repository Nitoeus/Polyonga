use super::SHARP_ANGLE;
use super::fan::{Fan, Sector};
use super::links::Links;
use crate::mesh::Mesh;
use crate::triangulate::{is_simple, project};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

/// Part of an edge that may disappear between its two new corners.
const USABLE: f32 = 0.95;
const PASSES: usize = 40;
const ATTEMPTS: usize = 24;

/// Width of every edge; zero for edges that stay as they are. The flag tells whether an
/// edge may end at a corner instead of fading out before it.
pub struct Widths(Vec<f32>, bool);

type CornerSectors = HashMap<(usize, u32), (usize, usize)>;

/// `sum(width * factor) <= room` for the edges that change the length of one side of a face.
struct Limit {
    parts: Vec<(usize, f32)>,
    room: f32,
}

impl Limit {
    /// The greatest width that fits when only wider edges are cut down to it.
    fn level(&self, widths: &[f32]) -> f32 {
        let mut shrinking: Vec<_> = self.parts.iter().filter(|p| p.1 > 0.0).map(|&(e, f)| (widths[e], f)).collect();
        shrinking.sort_by(|a, b| a.0.total_cmp(&b.0));
        let growth: f32 = self.parts.iter().filter(|p| p.1 < 0.0).map(|&(e, f)| widths[e] * f).sum();
        let (mut room, mut factors) = (self.room - growth, shrinking.iter().map(|s| s.1).sum::<f32>());
        for (width, factor) in shrinking {
            if room >= width * factors {
                room -= width * factor;
                factors -= factor;
            } else {
                return room / factors;
            }
        }
        f32::INFINITY
    }
}

impl Widths {
    pub fn of(&self, edge: usize) -> f32 {
        self.0[edge]
    }

    pub fn count(&self) -> usize {
        self.0.iter().filter(|w| **w > 0.0).count()
    }

    /// Gives every sharp edge the same width.
    pub fn wanted(links: &Links, normals: &[Vec3], width: f32) -> Self {
        let flat = SHARP_ANGLE.to_radians().cos();
        let mut widths = Self(vec![0.0; links.len()], false);
        for (edge, f, g) in links.pairs() {
            if normals[f].dot(normals[g]) < flat && normals[f] != Vec3::ZERO && normals[g] != Vec3::ZERO {
                widths.0[edge] = width;
            }
        }
        widths
    }

    /// Gives a width to chosen edges, which have to lie between two faces.
    pub fn only(links: &Links, edges: &[(u32, u32)], width: f32) -> Self {
        let chosen: HashSet<usize> = edges.iter().map(|&(a, b)| links.id(a, b)).collect();
        let inner = links.pairs().map(|(edge, _, _)| edge).filter(|e| chosen.contains(e));
        let mut widths = Self(vec![0.0; links.len()], true);
        inner.for_each(|edge| widths.0[edge] = width);
        widths
    }

    /// Whether an edge may end at a corner.
    pub fn has_ends(&self) -> bool {
        self.1
    }

    /// Gives the edges of a corner the width of the narrowest one, or less when they are equal.
    pub fn narrow(&mut self, edges: impl Iterator<Item = usize> + Clone) {
        let (least, most) = edges.clone().fold((f32::MAX, 0.0f32), |(a, b), e| (a.min(self.0[e]), b.max(self.0[e])));
        let width = if most > least * 1.05 { least } else { least * 0.8 };
        edges.for_each(|e| self.0[e] = width);
    }

    /// Reduces the widths until every face stays in shape. `None` when nothing can be beveled.
    pub fn fit(mut self, mesh: &Mesh, links: &Links, normals: &[Vec3]) -> Option<(Self, Vec<Fan>)> {
        let tangled = links.tangled(mesh);
        // Narrower strips would only add slivers.
        let least = (self.0.iter().copied().fold(0.0, f32::max) * 0.02).min(2e-4);
        let widths = &mut self;
        for attempt in 0..ATTEMPTS {
            let fans = Fan::all(mesh, links, normals, &tangled, widths);
            if fans.is_empty() {
                return None;
            }
            let corners = corner_sectors(&fans);
            let groups = groups(&fans, links.len());
            widths.shrink(&limits(mesh, links, &fans, &corners, &groups), &groups);
            let mut is_done = true;
            for w in &mut widths.0 {
                if *w > 0.0 && *w < least {
                    *w = 0.0;
                    is_done = false;
                }
            }
            if !is_done {
                continue;
            }
            for f in broken_faces(mesh, normals, &fans, &corners, widths) {
                is_done = false;
                for &v in &mesh.faces[f].verts {
                    let Some(&(fan, sector)) = corners.get(&(f, v)) else { continue };
                    let sector: &Sector = &fans[fan].sectors[sector];
                    for edge in [sector.start, sector.end].into_iter().flatten() {
                        widths.0[edge] *= if attempt < ATTEMPTS / 2 { 0.8 } else { 0.0 };
                    }
                }
            }
            if is_done {
                return Some((self, fans));
            }
        }
        None
    }

    /// Edges of a group have the same width, stored at the edge that stands for the group.
    fn shrink(&mut self, limits: &[Limit], groups: &[usize]) {
        for (edge, &group) in groups.iter().enumerate() {
            if self.0[edge] > 0.0 {
                self.0[group] = self.0[group].min(self.0[edge]);
            }
        }
        for _ in 0..PASSES {
            let mut changed = false;
            for limit in limits {
                let level = limit.level(&self.0);
                for &(edge, factor) in &limit.parts {
                    if factor > 0.0 && self.0[edge] > level * 1.0001 {
                        self.0[edge] = level;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for (edge, &group) in groups.iter().enumerate() {
            if self.0[edge] > 0.0 {
                self.0[edge] = self.0[group];
            }
        }
    }
}

fn corner_sectors(fans: &[Fan]) -> CornerSectors {
    let mut corners = CornerSectors::new();
    for (i, fan) in fans.iter().enumerate() {
        for (j, sector) in fan.sectors.iter().enumerate() {
            corners.extend(sector.faces.iter().map(|&f| ((f, fan.vertex), (i, j))));
        }
    }
    corners
}

/// Edges that continue each other. A curve of short edges only stays even with one width.
fn groups(fans: &[Fan], count: usize) -> Vec<usize> {
    let mut groups: Vec<usize> = (0..count).collect();
    let find = |groups: &mut Vec<usize>, mut e: usize| {
        while groups[e] != e {
            groups[e] = groups[groups[e]];
            e = groups[e];
        }
        e
    };
    for fan in fans {
        for sector in &fan.sectors {
            if let (Some(a), Some(b)) = (sector.start, sector.end)
                && (fan.sectors.len() == 2 || sector.is_straight)
            {
                let (a, b) = (find(&mut groups, a), find(&mut groups, b));
                groups[a.max(b)] = a.min(b);
            }
        }
    }
    (0..count).map(|e| find(&mut groups, e)).collect()
}

fn limits(mesh: &Mesh, links: &Links, fans: &[Fan], corners: &CornerSectors, groups: &[usize]) -> Vec<Limit> {
    let mut limits = Vec::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        for (a, b) in face.edges() {
            let line = mesh.positions[b as usize] - mesh.positions[a as usize];
            let length = line.length();
            let along = line / length.max(f32::MIN_POSITIVE);
            // The strip between two faces also needs room between opposite corners.
            for other in [Some(f), links.across(a, b)].into_iter().flatten() {
                let mut parts: Vec<(usize, f32)> = Vec::new();
                for (face, v, along) in [(f, a, along), (other, b, -along)] {
                    let Some(&(fan, sector)) = corners.get(&(face, v)) else { continue };
                    let sector = &fans[fan].sectors[sector];
                    for (edge, by) in [(sector.start, sector.by_start), (sector.end, sector.by_end)] {
                        let Some(edge) = edge.map(|e| groups[e]) else { continue };
                        let factor = by.dot(along);
                        match parts.iter_mut().find(|p| p.0 == edge) {
                            Some(part) => part.1 += factor,
                            None => parts.push((edge, factor)),
                        }
                    }
                }
                parts.retain(|p| p.1.abs() > 1e-5);
                if parts.iter().any(|p| p.1 > 0.0) {
                    limits.push(Limit { parts, room: length * USABLE });
                }
            }
        }
    }
    limits
}

/// Faces that would turn over or cross themselves.
fn broken_faces(mesh: &Mesh, normals: &[Vec3], fans: &[Fan], corners: &CornerSectors, widths: &Widths) -> Vec<usize> {
    let mut scratch = Mesh::default();
    let mut broken = Vec::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        if normals[f] == Vec3::ZERO || !face.verts.iter().any(|&v| corners.contains_key(&(f, v))) {
            continue;
        }
        scratch.positions.clear();
        scratch.positions.extend(face.verts.iter().map(|&v| match corners.get(&(f, v)) {
            Some(&(fan, sector)) => fans[fan].point(mesh, &fans[fan].sectors[sector], widths),
            None => mesh.positions[v as usize],
        }));
        let all: Vec<u32> = (0..scratch.positions.len() as u32).collect();
        let normal = scratch.area_vector(&all).normalize_or_zero();
        let flat: Vec<Vec2> = scratch.positions.iter().map(|&p| project(p, normals[f])).collect();
        if normal.dot(normals[f]) < 0.5 || !is_simple(&flat) {
            broken.push(f);
        }
    }
    broken
}
