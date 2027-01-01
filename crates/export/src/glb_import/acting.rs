//! What clips do to the shape keys of a model. Our clips move all keys with one name together,
//! while files have their own values for every shape.

use super::channel::Line;
use super::file::{File, Result, damaged};
use super::format::Sampler;
use super::mesh::Piece;
use super::morph::Form;
use super::names::numbered;
use super::notes::{self, Notes};
use polyonga_core::clip::Key;
use polyonga_core::{Easing, Rig};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Largest difference between values that are the same. Both can be measured and made simpler.
const SAME: f32 = 2e-3;
/// Part of a frame before a key, to see where a value comes from.
const BEFORE: f32 = 1e-3;
/// Shape keys of one skeleton that clips move. Each of them has a line in the editor.
const MOST_MOVED: usize = 1000;
/// Shapes that are compared before a shape key gets its own name.
const MOST_TRIES: usize = 50;

/// A shape key, and what it does in the clips.
pub struct Act {
    /// Its place in the lists of the file.
    pub number: usize,
    pub name: String,
    /// Its value where no clip changes it.
    pub own: f32,
    /// Keys by the number of the clip. It keeps its own value in all others.
    pub clips: Vec<(usize, Vec<Key>)>,
}

/// A node whose shape has shape keys.
pub struct Actor {
    pub node: usize,
    pub acts: Vec<Act>,
}

impl Actor {
    /// `None` without any shape keys.
    pub fn new(node: usize, pieces: &[Piece]) -> Option<Self> {
        let forms = pieces.iter().flat_map(|p| &p.forms);
        let act = |f: &Form| Act { number: f.number, name: f.name.clone(), own: f.value, clips: Vec::new() };
        let acts: BTreeMap<usize, Act> = forms.map(|f| (f.number, act(f))).collect();
        (!acts.is_empty()).then(|| Self { node, acts: acts.into_values().collect() })
    }

    /// Gives the keys of a piece the names that they have now.
    pub fn rename(&self, forms: &mut [Form]) {
        for form in forms {
            if let Some(act) = self.acts.iter().find(|a| a.number == form.number) {
                form.name.clone_from(&act.name);
            }
        }
    }
}

/// The values that an animation gives to all shape keys of a node.
pub struct Mix {
    /// Place of the node in the list of actors.
    pub actor: usize,
    pub line: Line,
    values: Vec<f32>,
    /// Number of values at every moment.
    count: usize,
}

impl Mix {
    /// Needs at least `least` values at every moment.
    pub fn read(file: &File, sampler: &Sampler, actor: usize, least: usize) -> Result<Self> {
        let line = Line::read(file, sampler)?;
        let values = file.numbers(sampler.output, &[("SCALAR", 1)])?;
        let count = values.len() / line.size();
        if count < least || count * line.size() != values.len() {
            return Err(damaged("an animation is not complete"));
        }
        Ok(Self { actor, line, values, count })
    }

    pub fn at(&self, key: usize, seconds: f32) -> f32 {
        self.line.at(seconds, |i| self.values[i * self.count + key])
    }
}

/// Value of a list of keys at a frame.
fn value(keys: &[Key], frame: f32) -> f32 {
    let next = keys.partition_point(|k| k.frame as f32 <= frame);
    match (next.checked_sub(1).map(|i| &keys[i]), keys.get(next)) {
        (Some(from), Some(to)) if from.easing != Easing::Hold => {
            let part = (frame - from.frame as f32) / (to.frame - from.frame) as f32;
            from.shift.x + (to.shift.x - from.shift.x) * part
        }
        (Some(key), _) | (None, Some(key)) => key.shift.x,
        (None, None) => 0.0,
    }
}

/// Whether one name is enough for two shape keys, because they always do the same.
fn is_same(a: &Act, b: &Act) -> bool {
    let is_near = |a: &[Key], b: &[Key], frame: f32| (value(a, frame) - value(b, frame)).abs() < SAME;
    let is_alike = |a: &[Key], b: &[Key]| {
        let mut frames = a.iter().chain(b).map(|k| k.frame as f32);
        frames.all(|f| is_near(a, b, f) && is_near(a, b, f - BEFORE))
    };
    let mut pairs = a.clips.iter().zip(&b.clips);
    a.clips.len() == b.clips.len() && pairs.all(|(a, b)| a.0 == b.0 && is_alike(&a.1, &b.1))
}

/// Writes what the shape keys do into the clips of a skeleton. Those that share a name with
/// another one, but do something else, get a new name.
pub fn perform(actors: &mut [Actor], rig: &mut Rig, clips: &[String], notes: &mut Notes) -> Result {
    if actors.iter().flat_map(|a| &a.acts).all(|act| act.clips.is_empty()) {
        return Ok(());
    }
    // The first key with a name, and how many numbers were given to a name.
    let mut first: HashMap<String, (usize, usize)> = HashMap::new();
    let mut given: HashMap<String, usize> = HashMap::new();
    let mut moved = Vec::new();
    for i in 0..actors.len() {
        let own: HashSet<String> = actors[i].acts.iter().map(|a| a.name.clone()).collect();
        let mut used = HashSet::new();
        for k in 0..actors[i].acts.len() {
            let act = &actors[i].acts[k];
            let fits = |name: &String| {
                let is_free = *name == act.name || !own.contains(name);
                let same = |&(j, l): &(usize, usize)| is_same(&actors[j].acts[l], act);
                is_free && !used.contains(name) && first.get(name).is_none_or(same)
            };
            let known = given.get(&act.name).copied().unwrap_or(1);
            let from = if known > MOST_TRIES { known + 1 } else { 1 };
            let Some((n, name)) = (from..).zip(numbered(&act.name, from)).find(|(_, name)| fits(name)) else {
                continue;
            };
            given.entry(act.name.clone()).and_modify(|g| *g = n.max(*g)).or_insert(n);
            used.insert(name.clone());
            if !first.contains_key(&name) {
                first.insert(name.clone(), (i, k));
                if !act.clips.is_empty() {
                    moved.push((i, k));
                }
            }
            actors[i].acts[k].name = name;
        }
    }
    notes.add_if(moved.len() > MOST_MOVED, notes::KEYS);
    for &(i, k) in moved.iter().take(MOST_MOVED) {
        write(&actors[i].acts[k], rig, clips)?;
    }
    Ok(())
}

fn write(act: &Act, rig: &mut Rig, clips: &[String]) -> Result {
    for (clip, keys) in &act.clips {
        // Measuring right after a key leaves a tiny rest.
        let value = |k: &Key| (k.frame, (k.shift.x * 1e4).round() / 1e4);
        rig.add_shape_track(&clips[*clip], &act.name, &keys.iter().map(value).collect::<Vec<_>>())?;
        let id = rig.find_shape(&act.name).map(|s| s.id);
        let held = keys.iter().filter(|k| k.easing == Easing::Hold);
        let held: Vec<_> = held.filter_map(|k| Some((id?, k.frame))).collect();
        rig.edit_clip(&clips[*clip], |clip| {
            clip.ease(&held, Easing::Hold);
            Ok(())
        })?;
    }
    Ok(())
}
