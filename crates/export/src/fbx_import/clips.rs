//! Clips. Angles and curves of files have many kinds, so every frame is measured.

use super::Reader;
use super::curve::Curve;
use super::layers::Track;
use super::morph_clips::{FormClip, FormTrack};
use super::movements::{Movements, Tracks, place};
use super::place::Spot;
use super::scene::Object;
use crate::glb_import::format::{Animation, Channel, Sampler, Target};
use crate::glb_import::notes;
use glam::DVec3;
use polyonga_core::clip::MAX_LENGTH;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Frames per second that are tried, the most common ones first.
const RATES: [u32; 9] = [30, 24, 25, 60, 50, 48, 15, 100, 120];
/// Part of a frame that a key may be off.
const OFF: f64 = 0.02;
/// Part of a frame before a jump where the old value still counts.
const BEFORE: f64 = 0.01;
/// Places of all objects in all clips together.
const MOST_PLACES: usize = 4_000_000;
/// Values of all shape keys in all clips together.
const MOST_VALUES: usize = 16_000_000;
/// Room for a movement without its values, counted in places.
const OWN: usize = 10;
/// Smallest change of a shape key that counts, where 1 is the whole form.
const SMALLEST: f64 = 1e-4;

/// What the clips needed so far.
#[derive(Default)]
pub struct Measured {
    pub work: usize,
    places: usize,
    values: usize,
}

/// Places of a node at all moments.
type Path = (usize, Vec<Spot>);

/// The moments of such a list in seconds.
type Moments = Vec<[f32; 1]>;

/// The moments of a clip.
struct Frames {
    start: f64,
    rate: u32,
    length: u32,
}

impl Frames {
    /// In seconds.
    fn at(&self, frame: f64) -> f64 {
        let seconds = self.start + frame / f64::from(self.rate);
        // Keys right at a frame count for it, whatever rounding does.
        if frame.fract() == 0.0 { seconds + 1e-7 } else { seconds }
    }

    fn all(&self) -> impl Iterator<Item = f64> {
        (0..=self.length).map(f64::from)
    }

    /// How much is measured for the tracks of one object. Every layer has to be looked at.
    fn size(&self, tracks: &[Track]) -> usize {
        let layers = tracks.iter().map(|t| t.0.len()).max().unwrap_or(0);
        let frames = (self.length as usize + 1) * if has_steps(tracks) { 2 } else { 1 };
        frames.saturating_mul(layers).saturating_add(OWN)
    }
}

/// A clip that was read, with the places of its objects at all moments.
struct Known {
    places: Vec<Path>,
    /// In seconds, for each of them.
    moments: Vec<Moments>,
    forms: FormClip,
}

impl Known {
    fn is_same(&self, other: &Self) -> bool {
        let is_near = |(a, b): (&Path, &Path)| {
            a.0 == b.0 && a.1.len() == b.1.len() && a.1.iter().zip(&b.1).all(|(a, b)| a.is_near(b))
        };
        self.forms == other.forms
            && self.places.len() == other.places.len()
            && self.places.iter().zip(&other.places).all(is_near)
    }
}

/// Rates that files name by a number.
fn named_rate(settings: &Object) -> u32 {
    match settings.whole("TimeMode").unwrap_or_default() {
        1 | 18 => 120,
        2 => 100,
        3 | 17 => 60,
        4 => 50,
        5 => 48,
        10 => 25,
        11 | 13 => 24,
        14 => settings.number("CustomFrameRate").map_or(30, |r| r.round().clamp(1.0, 120.0) as u32),
        _ => 30,
    }
}

fn has_steps(tracks: &[Track]) -> bool {
    tracks.iter().flat_map(Track::curves).any(Curve::has_steps)
}

impl Reader<'_> {
    pub(super) fn clips(&mut self) {
        let scene = self.scene;
        // Everything else cannot move here.
        let mut chain: HashSet<usize> = HashSet::new();
        for joint in self.parts.gltf.skins.iter().flat_map(|s| s.joints.iter().copied()) {
            let _ = self.line(joint).find(|&node| !chain.insert(node));
        }
        let stacks = || scene.order.iter().map(|id| scene.objects[id]).filter(|o| o.kind == "AnimationStack");
        let mut names: HashMap<&str, usize> = HashMap::new();
        stacks().for_each(|s| *names.entry(short(s.name())).or_default() += 1);
        let mut known: Vec<Known> = Vec::new();
        for stack in stacks() {
            let Some(movements) = self.movements(stack, &chain) else {
                self.notes.add(notes::CLIPS);
                continue;
            };
            if movements.is_empty() {
                continue;
            }
            let Some(clip) = self.measure(stack, &movements) else {
                self.notes.add(notes::CLIPS);
                continue;
            };
            // Some programs write a clip once by itself and once from their list of clips.
            if !known.iter().any(|k| k.is_same(&clip)) {
                self.add(&clip);
                if names[clip.forms.name.as_str()] > 1 {
                    known.push(clip);
                }
            }
        }
    }

    /// Places of all objects and values of all shape keys at every frame. `None` for clips
    /// that are too long.
    fn measure(&mut self, stack: Object, movements: &Movements) -> Option<Known> {
        let times = || movements.curves().flat_map(|c| c.times.iter().copied());
        let keys = (times().fold(f64::INFINITY, f64::min), times().fold(f64::NEG_INFINITY, f64::max));
        // The part that is played can be longer or shorter than the keys. Some files name the
        // time of the whole scene there.
        let limit = |name: &str| stack.whole(name).map(|t| t as f64 / self.scene.second);
        let played = limit("LocalStart").zip(limit("LocalStop"));
        let played = played.filter(|p| p.1 > p.0 && p.0 <= keys.1 && p.1 >= keys.0);
        let fits = |p: &(f64, f64)| (p.1 - p.0) * f64::from(RATES[0]) <= f64::from(MAX_LENGTH);
        let (start, end) = played.into_iter().chain([keys]).find(fits)?;
        let is_whole = |rate: &u32| {
            times().filter(|t| (start..=end).contains(t)).chain([end]).all(|t| {
                let frame = (t - start) * f64::from(*rate);
                (frame - frame.round()).abs() < OFF
            })
        };
        let named = named_rate(&self.scene.settings);
        let known = RATES.contains(&named).then_some(named);
        let mut rate = known.into_iter().chain(RATES).find(is_whole).or(known).unwrap_or(RATES[0]);
        let length = |rate: u32| ((end - start) * f64::from(rate)).round();
        if length(rate) > f64::from(MAX_LENGTH) {
            rate = RATES[0];
        }
        let frames = Frames { start, rate, length: length(rate) as u32 };
        let (places, moments) = self.paths(movements, &frames)?;
        let tracks = self.form_tracks(movements, &frames)?;
        let forms = FormClip { name: short(stack.name()).to_owned(), rate, length: frames.length, tracks };
        Some(Known { places, moments, forms })
    }

    /// `None` when there are too many places.
    fn paths(&mut self, movements: &Movements, frames: &Frames) -> Option<(Vec<Path>, Vec<Moments>)> {
        // A skeleton that stands still still plays the clip when it holds shape keys.
        let first = |&skin: &usize| self.parts.gltf.skins[skin].joints.first().copied();
        let still: BTreeSet<usize> =
            self.channels.skins.iter().filter(|_| movements.places.is_empty()).filter_map(first).collect();
        let sizes = movements.places.values().map(|t| frames.size(t));
        let more = sizes.fold(still.len().saturating_mul(OWN), usize::saturating_add);
        if more > MOST_PLACES - self.measured.places {
            return None;
        }
        self.measured.places += more;
        let moments = |own: &[f64]| own.iter().map(|f| [(f / f64::from(frames.rate)) as f32]).collect();
        let one = |(&node, tracks): (&usize, &Tracks)| {
            let own: Vec<f64> = if has_steps(tracks) {
                frames.all().flat_map(|f| [f - BEFORE, f]).skip(1).collect()
            } else {
                frames.all().collect()
            };
            let joint = &self.models[node].joint;
            let spots = own.iter().map(|&frame| self.spot(node, place(joint, tracks, frames.at(frame))));
            ((node, spots.collect()), moments(&own))
        };
        // The second moment tells the length of a frame.
        let mut few = vec![0.0, 1.0, f64::from(frames.length)];
        few.retain(|f| *f <= f64::from(frames.length));
        few.dedup();
        let rest = |node: usize| {
            let spot = self.spot(node, self.models[node].joint.rest());
            ((node, vec![spot; few.len()]), moments(&few))
        };
        Some(movements.places.iter().map(one).chain(still.into_iter().map(rest)).unzip())
    }

    /// Shape keys that do not simply keep the value that they have without clips. `None` when
    /// there are too many and nothing else moves.
    fn form_tracks(&mut self, movements: &Movements, frames: &Frames) -> Option<Vec<FormTrack>> {
        let (mut out, mut names) = (Vec::new(), HashSet::new());
        let mut is_complete = true;
        for (id, track) in &movements.forms {
            let channel = &self.channels.all[id];
            // Shapes can share a name when their keys also share their movements.
            if names.contains(&channel.name) || track.stays(channel.percent, channel.whole * SMALLEST) {
                continue;
            }
            let more = frames.size(std::slice::from_ref(track));
            if more > MOST_VALUES - self.measured.values {
                is_complete = false;
                continue;
            }
            self.measured.values += more;
            let rest = DVec3::X * channel.percent;
            let value = |frame: f64| channel.part(track.shift(frames.at(frame), rest).x);
            let values: Vec<f32> = frames.all().map(value).collect();
            let has_steps = has_steps(std::slice::from_ref(track));
            let before = has_steps.then(|| frames.all().map(|f| value(f - BEFORE)).collect());
            if let Some(track) = FormTrack::new(&channel.name, channel.value(), &values, before) {
                names.insert(&channel.name);
                out.push(track);
            }
        }
        self.notes.add_if(!is_complete, notes::KEY_MOVEMENTS);
        (is_complete || !out.is_empty() || !movements.places.is_empty()).then_some(out)
    }

    fn add(&mut self, clip: &Known) {
        if !clip.places.is_empty() {
            let mut animation = Animation { name: FormClip::mark(self.clips.len()), ..Animation::default() };
            for ((node, spots), moments) in clip.places.iter().zip(&clip.moments) {
                let input = self.parts.reals(moments.iter().copied());
                let outputs = [
                    ("translation", self.parts.reals(spots.iter().map(|s| s.shift.as_vec3().to_array()))),
                    ("rotation", self.parts.reals(spots.iter().map(|s| s.turn.as_quat().to_array()))),
                    ("scale", self.parts.reals(spots.iter().map(|s| s.size.as_vec3().to_array()))),
                ];
                for (path, output) in outputs {
                    let target = Target { node: Some(*node), path: path.into() };
                    animation.channels.push(Channel { sampler: animation.samplers.len(), target });
                    animation.samplers.push(Sampler { input, output, interpolation: "LINEAR".into() });
                }
            }
            self.parts.gltf.animations.push(animation);
        }
        self.clips.push(clip.forms.clone());
    }
}

/// Programs write the name of the skeleton in front of that of the clip.
fn short(name: &str) -> &str {
    name.rsplit('|').find(|part| !part.trim().is_empty()).unwrap_or(name).trim()
}
