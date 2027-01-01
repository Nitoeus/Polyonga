//! Shape keys, which these files call blend shapes: a channel with a value in percent, and a
//! shape that says how far the points move.

use super::movements::PERCENT;
use super::scene::Object;
use super::{Reader, Result};
use crate::glb_import::format::MeshPart;
use crate::glb_import::names::cut;
use glam::{DMat3, DVec3, Vec3};
use polyonga_core::morph::{MOST_KEYS, clean_value};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};

const STEPS: &str = "steps between the rest and the form of a shape key were left out";
const MANY: &str = "there were too many shape keys, so some were left out";

/// The value of the whole form, unless a file says something else.
const WHOLE: f64 = 100.0;
/// Movements of points in all shape keys together.
const MOST_MOVES: usize = 24_000_000;
/// Every list needs as much room as this many of them, however short it is.
const OWN: usize = 40;
/// Letters of a name that stay. The reader of GLB files cuts names later than this, so that
/// those with a number behind them stay as they are.
const LONGEST: usize = 100;
/// Larger numbers come from damaged files.
const FARTHEST: f32 = 1e9;

/// A shape key of the file.
pub struct Channel<'a> {
    pub name: String,
    /// Value while no clip plays, and the one of the whole form.
    pub percent: f64,
    pub whole: f64,
    shape: Object<'a>,
    /// Shares of the points in percent, which only Blender writes.
    shares: Option<&'a [f64]>,
}

/// All shape keys by their numbers in the file.
#[derive(Default)]
pub struct Channels<'a> {
    pub all: HashMap<i64, Channel<'a>>,
    /// Those of every surface.
    pub of: HashMap<i64, Vec<i64>>,
    /// Skins of the surfaces with shape keys.
    pub skins: Vec<usize>,
    moves: usize,
}

impl Channel<'_> {
    pub fn value(&self) -> f32 {
        self.part(self.percent)
    }

    /// Part of the whole form at a value in percent.
    pub fn part(&self, percent: f64) -> f32 {
        clean_value((percent / self.whole) as f32)
    }

    /// Ways of the points. What does not fit to the surface is left out.
    fn moves(&self, points: usize) -> impl Iterator<Item = (usize, DVec3)> {
        let record = self.shape.record;
        let ways = record.reals("Vertices").as_chunks::<3>().0;
        let listed = record.wholes("Indexes");
        let share = |i: usize| self.shares.and_then(|all| all.get(i)).map_or(1.0, |s| s / WHOLE);
        let is_whole = listed.is_empty() && ways.len() == points;
        // Only as much of the list is looked at as there are ways.
        ways.iter().enumerate().filter_map(move |(i, way)| {
            let point = if is_whole { i } else { usize::try_from(*listed.get(i)?).ok()? };
            (point < points).then(|| (point, DVec3::from(*way) * share(i)))
        })
    }
}

/// Name of a channel without that of the deformer, which Maya writes in front of it.
fn plain_name<'a>(name: &'a str, deformer: &str) -> &'a str {
    let Some((front, own)) = name.split_once('.').filter(|n| !n.1.trim().is_empty()) else { return name };
    let kind = front.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_').to_lowercase();
    if front == deformer || kind.ends_with("blendshape") { own.trim() } else { name }
}

/// The name itself, or the first one with a number that is free.
pub fn free_name(name: &str, is_free: impl Fn(&str) -> bool) -> String {
    let numbered = (2..).map(|n| format!("{name}_{n}"));
    std::iter::once(name.to_owned()).chain(numbered).find(|n| is_free(n)).unwrap_or_default()
}

/// Value of a channel in percent. Some programs write it into the settings and others next to
/// them.
fn percent(channel: &Object) -> f64 {
    let own = channel.has(PERCENT).then(|| channel.number(PERCENT)).flatten();
    let beside = || channel.record.child(PERCENT).and_then(|c| c.real(0));
    own.or_else(beside).or_else(|| channel.number(PERCENT)).unwrap_or(0.0)
}

/// The points of some corners, each once, and which of them every corner has. `places` has
/// room for all points and stays empty.
fn distinct(corners: &[usize], places: &mut [u32]) -> (Vec<usize>, Vec<u32>) {
    let mut points = Vec::new();
    let one = |&point: &usize| {
        if places[point] == u32::MAX {
            places[point] = points.len() as u32;
            points.push(point);
        }
        places[point]
    };
    let sources = corners.iter().map(one).collect();
    points.iter().for_each(|&p| places[p] = u32::MAX);
    (points, sources)
}

impl<'a> Reader<'a> {
    /// Finds the shape keys of all surfaces.
    pub(super) fn find_channels(&mut self) -> Result {
        let scene = self.scene;
        let surfaces = scene.order.iter().map(|id| scene.objects[id]).filter(|o| o.detail == "Mesh");
        for surface in surfaces.filter(|o| o.kind == "Geometry") {
            self.count(scene.links_below(surface.id).len())?;
            let (mut names, mut own) = (HashSet::new(), Vec::new());
            for deformer in scene.below(surface.id, "Deformer").filter(|d| d.detail == "BlendShape") {
                self.count(scene.links_below(deformer.id).len())?;
                for object in scene.below(deformer.id, "Deformer").filter(|d| d.detail == "BlendShapeChannel") {
                    self.count(1 + scene.links_below(object.id).len())?;
                    if self.channels.all.contains_key(&object.id) {
                        continue;
                    }
                    let Some(mut channel) = self.channel(object, &deformer) else { continue };
                    if own.len() == MOST_KEYS {
                        self.notes.add(MANY);
                        break;
                    }
                    channel.name = free_name(&channel.name, |n| !names.contains(n));
                    names.insert(channel.name.clone());
                    own.push(object.id);
                    self.channels.all.insert(object.id, channel);
                }
            }
            if !own.is_empty() {
                self.channels.of.insert(surface.id, own);
            }
        }
        self.part_twins();
        Ok(())
    }

    /// `None` for a channel without a shape.
    fn channel(&mut self, object: Object<'a>, deformer: &Object) -> Option<Channel<'a>> {
        let weights = object.record.reals("FullWeights");
        let weight = |i: usize| weights.get(i).copied().filter(|w| w.is_finite()).unwrap_or(WHOLE);
        let shapes = || self.scene.below(object.id, "Geometry").filter(|g| g.detail == "Shape").enumerate();
        // The others are steps on the way to this one.
        let (i, shape) = shapes().max_by(|a, b| weight(a.0).total_cmp(&weight(b.0)))?;
        let count = shapes().count();
        self.notes.add_if(count > 1, STEPS);
        let is_blender = self.scene.is_blender;
        // It has no steps, and writes the share of every point instead.
        let is_shared = is_blender && count == 1 && weights.len() == shape.record.wholes("Indexes").len();
        let shares = (is_shared && weights.iter().any(|w| *w != WHOLE)).then_some(weights);
        let whole = if is_blender || weight(i) < 1e-3 { WHOLE } else { weight(i) };
        // Names in Blender can have a dot, but never that of the deformer.
        let name = if is_blender { object.name() } else { plain_name(object.name(), deformer.name()) };
        let name = [name, shape.name(), "key"]
            .into_iter()
            .map(|n| cut(n, LONGEST))
            .find(|n| !n.is_empty())
            .unwrap_or_default()
            .to_owned();
        Some(Channel { name, percent: percent(&object), whole, shape, shares })
    }

    /// Gives the parts of a mesh the shape keys of a surface. `corners` are the points of the
    /// corners of every part, and `turn` leads to the space of the mesh.
    pub(super) fn forms(
        &mut self,
        surface: i64,
        points: usize,
        corners: &[Vec<usize>],
        turn: DMat3,
        mesh: &mut MeshPart,
    ) {
        let Some(ids) = self.channels.of.get(&surface).cloned() else { return };
        let (mut names, mut values) = (Vec::new(), Vec::new());
        let mut moved = vec![Vec3::ZERO; points];
        // Corners of one point move together, so the lists only have it once.
        let mut places = vec![u32::MAX; points];
        let mut used = Vec::with_capacity(corners.len());
        for (part, corners) in mesh.primitives.iter_mut().zip(corners) {
            let (points, sources) = distinct(corners, &mut places);
            used.push(points);
            part.sources = sources;
        }
        // A list for parts that do not move, which many shape keys can share.
        let mut still: Vec<Option<usize>> = vec![None; used.len()];
        for id in ids {
            let channel = &self.channels.all[&id];
            let listed = channel.shape.record.reals("Vertices").len() / 3;
            self.channels.moves += listed + used.iter().map(|u| u.len() + OWN).sum::<usize>();
            if self.channels.moves > MOST_MOVES {
                self.notes.add(MANY);
                break;
            }
            for (point, way) in channel.moves(points) {
                let way = (turn * way).as_vec3();
                let is_sound = way.is_finite() && way.abs().max_element() < FARTHEST;
                moved[point] = if is_sound { way } else { Vec3::ZERO };
            }
            names.push(channel.name.clone());
            values.push(channel.value());
            for ((part, used), still) in mesh.primitives.iter_mut().zip(&used).zip(&mut still) {
                let is_still = used.iter().all(|&p| moved[p] == Vec3::ZERO);
                let mut list = || self.parts.reals(used.iter().map(|&p| moved[p].to_array()));
                let list = if is_still { *still.get_or_insert_with(list) } else { list() };
                part.targets.push(BTreeMap::from([("POSITION".to_owned(), list)]));
            }
            channel.moves(points).for_each(|m| moved[m.0] = Vec3::ZERO);
        }
        mesh.weights = values;
        mesh.extras = json!({ "targetNames": names });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_what_maya_writes_in_front() {
        for (name, deformer, wanted) in [
            ("blendShape1.smile", "blendShape1", "smile"),
            ("hero:blendShape1.smile", "hero:blendShape1", "smile"),
            ("body_blendShape.smile", "other", "smile"),
            ("face.smile", "face", "smile"),
            ("mouth.L", "blendShape1", "mouth.L"),
            ("blendShape1.mouth.L", "blendShape1", "mouth.L"),
            ("blendShape1.", "blendShape1", "blendShape1."),
            ("smile", "smile", "smile"),
        ] {
            assert_eq!(plain_name(name, deformer), wanted);
        }
    }
}
