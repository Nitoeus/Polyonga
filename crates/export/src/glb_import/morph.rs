//! Shape keys of a file, which are called targets there.

use super::file::{File, Result};
use super::format::{MeshPart, Primitive};
use super::mesh::Piece;
use super::names::{numbered, short};
use super::{Reader, notes};
use glam::Vec3;
use polyonga_core::morph::{MOST_KEYS, clean_value};
use serde_json::Value;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Ways of points that are kept for all shapes together.
const MOST_KEPT: usize = 15_000_000;
/// Room for a shape key without its ways, such as for its name, counted in ways.
const OWN: usize = 40;
/// Ways that are read. Several parts of a shape can share long lists and use a few of them.
const MOST_READ: usize = 100_000_000;

/// A shape key of a piece.
#[derive(Clone)]
pub struct Form {
    /// Its place in the lists of the file.
    pub number: usize,
    pub name: String,
    pub value: f32,
    /// Way of every point of the piece.
    pub moves: Vec<Vec3>,
}

impl Form {
    pub fn is_empty(&self) -> bool {
        self.moves.iter().all(|m| *m == Vec3::ZERO)
    }
}

/// How much was read so far.
#[derive(Default)]
pub struct Amount {
    kept: usize,
    read: usize,
}

/// What the shape keys do to those points of a list that are used.
pub struct Ways<'a> {
    /// Place in the list for every point, unless they are the same.
    sources: &'a [u32],
    used: Vec<u32>,
    /// A way for each of them by the number of the key. Empty for keys that do nothing here.
    lists: Vec<Vec<Vec3>>,
    /// The same for points that always move together. Files repeat those, but closed lips also
    /// have points in one place.
    marks: Vec<u64>,
}

impl<'a> Ways<'a> {
    pub fn read(file: &File, primitive: &'a Primitive, indices: &[u32], points: usize, keys: usize) -> Result<Self> {
        let sources = &primitive.sources[..];
        let points = known_points(primitive).unwrap_or(points);
        let mut used = if keys == 0 { Vec::new() } else { indices.iter().map(|&v| source(sources, v)).collect() };
        used.sort_unstable();
        used.dedup();
        used.retain(|&v| (v as usize) < points);
        let (mut lists, mut marks) = (vec![Vec::new(); keys], vec![0; used.len()]);
        for (number, (target, list)) in primitive.targets.iter().zip(&mut lists).enumerate() {
            let Some(&position) = target.get("POSITION") else { continue };
            let all = file.moves(position, points)?;
            let ways: Vec<Vec3> = used.iter().map(|&v| all[v as usize]).collect();
            if ways.iter().all(|w| *w == Vec3::ZERO) {
                continue;
            }
            for (mark, way) in marks.iter_mut().zip(&ways).filter(|(_, w)| **w != Vec3::ZERO) {
                let mut hasher = DefaultHasher::new();
                (*mark, number, way.to_array().map(f32::to_bits)).hash(&mut hasher);
                *mark = hasher.finish();
            }
            *list = ways;
        }
        Ok(Self { sources, used, lists, marks })
    }

    fn place(&self, point: u32) -> Option<usize> {
        self.used.binary_search(&source(self.sources, point)).ok()
    }

    /// The same number for points that every key moves the same way.
    pub fn mark(&self, point: u32) -> u64 {
        self.place(point).map_or(0, |i| self.marks[i])
    }

    /// Adds a point to the keys of a piece.
    pub fn add_to(&self, forms: &mut [Form], point: u32) {
        let place = self.place(point);
        let way = |list: &Vec<Vec3>| place.and_then(|i| list.get(i)).copied().unwrap_or_default();
        forms.iter_mut().zip(&self.lists).for_each(|(form, list)| form.moves.push(way(list)));
    }
}

fn source(sources: &[u32], point: u32) -> u32 {
    sources.get(point as usize).copied().unwrap_or(point)
}

/// Length of the lists of the shape keys, where points that are the same have one place there.
fn known_points(primitive: &Primitive) -> Option<usize> {
    Some(*primitive.sources.iter().max()? as usize + 1)
}

/// Keys without any points yet. Only names tell people what they are, so each needs its own.
fn empty_forms(mesh: &MeshPart, count: usize) -> Vec<Form> {
    let given = |extras: &Value, i: usize| {
        let name = extras["targetNames"][i].as_str().map(short);
        name.filter(|n| !n.is_empty()).map(str::to_owned)
    };
    let mut known = HashSet::new();
    let one = |number: usize| {
        // Some programs write the names to the parts of the shape.
        let all = std::iter::once(&mesh.extras).chain(mesh.primitives.iter().take(1).map(|p| &p.extras));
        let name = all.into_iter().find_map(|extras| given(extras, number));
        let name = name.unwrap_or_else(|| format!("key {}", number + 1));
        let name = numbered(&name, 1).find(|n| !known.contains(n)).unwrap_or_default();
        known.insert(name.clone());
        Form { number, name, value: 0.0, moves: Vec::new() }
    };
    (0..count).map(one).collect()
}

impl Reader<'_> {
    /// The shape keys of a shape, as far as there is room for them.
    pub(super) fn forms(&mut self, mesh: &MeshPart) -> Vec<Form> {
        let wanted = mesh.primitives.iter().map(|p| p.targets.len()).max().unwrap_or(0);
        if wanted == 0 {
            return Vec::new();
        }
        let (mut kept, mut read) = (0_usize, 0_usize);
        for primitive in &mesh.primitives {
            let length = |list: Option<usize>| list.and_then(|i| self.file.count(i).ok());
            let points = || length(primitive.attributes.get("POSITION").copied()).unwrap_or(0);
            let points = known_points(primitive).unwrap_or_else(points);
            read = read.saturating_add(points);
            kept = kept.saturating_add(length(primitive.indices).unwrap_or(points).min(points)).saturating_add(OWN);
        }
        let Amount { kept: old, read: old_read } = self.amount;
        let room = ((MOST_KEPT - old) / kept).min((MOST_READ - old_read) / read.max(1));
        let count = wanted.min(MOST_KEYS).min(room);
        self.notes.add_if(count < wanted, notes::KEYS);
        self.amount = Amount { kept: old + kept * count, read: old_read + read * count };
        empty_forms(mesh, count)
    }

    /// Small files can use the same shape many times.
    pub(super) fn count_again(&mut self, pieces: &mut [Piece]) {
        let more: usize = pieces.iter().flat_map(|p| &p.forms).map(|f| f.moves.len() + OWN).sum();
        if more > MOST_KEPT - self.amount.kept {
            pieces.iter_mut().for_each(|p| p.forms.clear());
            self.notes.add(notes::KEYS);
        } else {
            self.amount.kept += more;
        }
    }

    /// The parts of the shape of a node. Its shape keys have the values that belong to the node.
    pub(super) fn shaped(&mut self, node: usize) -> Result<Vec<Piece>> {
        let parts = &self.file.parts;
        let Some(index) = parts.nodes[node].mesh else { return Ok(Vec::new()) };
        let mut pieces = self.pieces(index)?;
        let own = &parts.nodes[node].weights;
        let values = if own.is_empty() { &parts.meshes[index].weights } else { own };
        for form in pieces.iter_mut().flat_map(|p| &mut p.forms) {
            form.value = clean_value(values.get(form.number).copied().unwrap_or(0.0));
        }
        Ok(pieces)
    }
}

/// Leaves keys out where a shape with several pictures was split and they move nothing.
pub fn drop_idle(pieces: &mut [Piece]) {
    if pieces.len() < 2 {
        return;
    }
    let idle: Vec<Vec<bool>> = pieces.iter().map(|p| p.forms.iter().map(Form::is_empty).collect()).collect();
    for (i, piece) in pieces.iter_mut().enumerate() {
        // A key that does nothing at all stays once.
        let is_needed = |key: usize| !idle[i][key] || (i == 0 && idle.iter().all(|p| p[key]));
        let mut key = 0..;
        piece.forms.retain(|_| key.next().is_some_and(is_needed));
    }
}
