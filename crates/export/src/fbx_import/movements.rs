//! What the curves of a clip move: bones and shape keys.

use super::Reader;
use super::curve::Curve;
use super::layers::{Mode, Track, Values};
use super::place::{Joint, Spot};
use super::scene::Object;
use crate::glb_import::notes;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// Keys of one clip.
const MOST_KEYS: usize = 12_000_000;
/// Keys and movements that are looked at for all clips, because small files can use the same
/// ones many times.
const MOST_WORK: usize = 100_000_000;

/// Movements of an object: place, rotation and size.
pub type Tracks = [Track; 3];

const SETTINGS: [&str; 3] = ["Lcl Translation", "Lcl Rotation", "Lcl Scaling"];
const DIRECTIONS: [&str; 3] = ["d|X", "d|Y", "d|Z"];
/// Setting of a shape key, and its curve. Only the first of three numbers is used.
pub const PERCENT: &str = "DeformPercent";
pub const PERCENT_CURVE: &str = "d|DeformPercent";

#[derive(Default)]
pub struct Movements {
    /// By the nodes.
    pub places: BTreeMap<usize, Tracks>,
    /// By the channels of the shape keys.
    pub forms: BTreeMap<i64, Track>,
}

impl Movements {
    pub fn is_empty(&self) -> bool {
        self.places.is_empty() && self.forms.is_empty()
    }

    pub fn curves(&self) -> impl Iterator<Item = &Curve> {
        self.places.values().flatten().chain(self.forms.values()).flat_map(Track::curves)
    }
}

/// What a movement changes.
enum Target {
    /// A node, and the place of the setting in the list.
    Node(usize, usize),
    Form(i64),
}

/// Place of an object at a moment.
pub fn place(joint: &Joint, [shift, turn, size]: &Tracks, seconds: f64) -> Spot {
    joint.at(shift.shift(seconds, joint.shift), turn.turn(seconds, joint), size.size(seconds, joint.size))
}

/// Whether the values of a curve change.
fn is_moving(curve: &Object) -> bool {
    let values = curve.record.reals("KeyValueFloat");
    values.iter().any(|v| (v - values[0]).abs() > 1e-6)
}

impl<'a> Reader<'a> {
    /// Whether so much more can be looked at.
    pub(super) fn has_time_for(&mut self, more: usize) -> bool {
        self.measured.work = self.measured.work.saturating_add(more);
        self.measured.work <= MOST_WORK
    }

    /// The curve of one part of a movement.
    pub(super) fn curve_of(&self, change: i64, part: &str) -> Option<Object<'a>> {
        let mut links = self.scene.links_below(change).iter().filter(|l| l.setting == part);
        links.find_map(|l| self.scene.objects.get(&l.id).filter(|o| o.kind == "AnimationCurve").copied())
    }

    fn target(&self, change: &Object) -> Option<Target> {
        self.scene.links_above(change.id).iter().find_map(|l| {
            if l.setting == PERCENT && self.channels.all.contains_key(&l.id) {
                return Some(Target::Form(l.id));
            }
            let which = SETTINGS.iter().position(|s| *s == l.setting)?;
            Some(Target::Node(*self.node_of.get(&l.id)?, which))
        })
    }

    /// Movements of a clip, or `None` when there are too many.
    pub(super) fn movements(&mut self, stack: Object, chain: &HashSet<usize>) -> Option<Movements> {
        let scene = self.scene;
        let mut out = Movements::default();
        let mut curves: HashMap<i64, Option<Rc<Curve>>> = HashMap::new();
        let mut keys = 0;
        let mut known = HashSet::new();
        for (level, layer) in scene.below(stack.id, "AnimationLayer").enumerate() {
            let is_mute = level > 0 && layer.whole("Mute").is_some_and(|m| m != 0);
            if is_mute || !known.insert(layer.id) {
                continue;
            }
            if !self.has_time_for(scene.links_below(layer.id).len()) {
                return None;
            }
            for change in scene.below(layer.id, "AnimationCurveNode") {
                // Finding what it moves takes as long as many keys.
                let links = scene.links_above(change.id).len() + scene.links_below(change.id).len();
                if !self.has_time_for(20 + links) {
                    return None;
                }
                let Some(target) = self.target(&change).filter(|_| known.insert(change.id)) else { continue };
                let parts = match target {
                    Target::Node(..) => DIRECTIONS.map(Some),
                    Target::Form(_) => [Some(PERCENT_CURVE), None, None],
                };
                let found = parts.map(|part| self.curve_of(change.id, part?));
                let count = |curve: &Object| curve.record.wholes("KeyTime").len();
                if !self.has_time_for(found.iter().flatten().map(count).sum()) {
                    return None;
                }
                // Everything else cannot move here.
                if matches!(target, Target::Node(node, _) if !chain.contains(&node)) {
                    self.notes.add_if(found.iter().flatten().any(is_moving), notes::MOVEMENTS);
                    continue;
                }
                let mut values = Values {
                    curves: [None, None, None],
                    usual: parts.map(|p| change.number(p?)),
                    mode: Mode::of(&layer, level),
                };
                for (curve, found) in values.curves.iter_mut().zip(found) {
                    let Some(found) = found else { continue };
                    if !curves.contains_key(&found.id) {
                        keys += count(&found);
                        if keys > MOST_KEYS {
                            return None;
                        }
                    }
                    let read = || Curve::new(found.record, scene.second).map(Rc::new);
                    curve.clone_from(curves.entry(found.id).or_insert_with(read));
                }
                let track = match target {
                    Target::Node(node, which) => &mut out.places.entry(node).or_default()[which],
                    Target::Form(channel) => out.forms.entry(channel).or_default(),
                };
                track.0.push(values);
            }
        }
        // Some bones are only held in another place. Without any curve there is no clip.
        if out.curves().next().is_none() {
            return Some(Movements::default());
        }
        out.places.retain(|&node, tracks| {
            let joint = &self.models[node].joint;
            tracks.iter().any(|t| t.curves().next().is_some()) || !place(joint, tracks, 0.0).is_near(&joint.rest())
        });
        Some(out)
    }
}
