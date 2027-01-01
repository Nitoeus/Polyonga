//! Shape keys in the clips of a finished project. The reader of GLB files only knows what the
//! bones do, so the clips have a mark instead of a name until their shape keys are added.

use super::Result;
use crate::curve::{Curve, needed};
use crate::glb_import::names::short;
use crate::glb_import::{Imported, notes};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::{Document, Easing, Evaluator, ObjectId, Rig};
use std::collections::HashSet;

/// How far a value may be off, where 1 is the whole form.
const ERROR: f32 = 1e-3;
/// Changes within a single frame that are at least this large can be jumps.
const JUMP: f32 = 0.01;
/// Files for Godot end the names of clips that repeat with this.
const LOOP: &str = "-loop";
/// Keys that the clips of all skeletons get, which can have the same ones.
const MOST_KEYS: usize = 6_000_000;
/// Tracks that are looked at for all skeletons.
const MOST_LOOKS: usize = 100_000_000;

/// What is left for all skeletons together.
struct Room {
    keys: usize,
    looks: usize,
}

/// Takes a part of what is left, if there is enough.
fn take(left: &mut usize, count: usize) -> bool {
    let rest = left.checked_sub(count);
    *left = rest.unwrap_or(*left);
    rest.is_some()
}

#[derive(Clone, PartialEq)]
struct Key {
    frame: u32,
    value: f32,
    /// Whether the value stays until the next key.
    is_held: bool,
}

/// Values of a shape key in a clip.
#[derive(Clone, PartialEq)]
pub struct FormTrack {
    pub name: String,
    keys: Vec<Key>,
    /// Whether it ends as it begins.
    is_closed: bool,
}

/// A clip with its shape keys.
#[derive(Clone, PartialEq)]
pub struct FormClip {
    pub name: String,
    pub rate: u32,
    pub length: u32,
    pub tracks: Vec<FormTrack>,
}

impl FormTrack {
    /// `values` are those of all frames, and `before` those right before them when there are
    /// jumps. `None` when it always has its usual value.
    pub fn new(name: &str, usual: f32, values: &[f32], before: Option<Vec<f32>>) -> Option<Self> {
        let is_near = |a: f32, b: f32| (a - b).abs() < ERROR;
        let (first, last) = (*values.first()?, *values.last()?);
        if values.iter().all(|&v| is_near(v, usual)) {
            return None;
        }
        // Whether the value of a frame stays until right before the next one.
        let is_held = |i: usize| {
            let (now, next) = (values[i], values.get(i + 1).copied().unwrap_or(values[i]));
            before.as_ref().and_then(|b| b.get(i + 1)).is_some_and(|&b| is_near(b, now) && (next - now).abs() > JUMP)
        };
        let curve: Curve<f32> = values.iter().enumerate().map(|(i, &v)| (i as f32, v)).collect();
        let error = |[a, b]: [f32; 2], part: f32, wanted: f32| (a + (b - a) * part - wanted).abs() / ERROR;
        let mut keys: Vec<Key> = Vec::new();
        for i in needed(&curve, error) {
            let key = Key { frame: i as u32, value: values[i], is_held: is_held(i) };
            match keys.last_mut() {
                // One key holds the value until the jump.
                Some(last) if key.is_held && !last.is_held && is_near(last.value, key.value) => last.is_held = true,
                Some(last) if last.frame == key.frame => {}
                _ => keys.push(key),
            }
        }
        if let [one, other] = &keys[..]
            && is_near(one.value, other.value)
        {
            keys.truncate(1);
        }
        Some(Self { name: name.to_owned(), keys, is_closed: is_near(first, last) })
    }
}

impl FormClip {
    /// Stands for the name of a clip by its number.
    pub fn mark(number: usize) -> String {
        format!("\u{1}{number}")
    }

    /// Gives a skeleton this clip. `names` are those of the shape keys that it moves, and `room`
    /// is left for their keys. Returns a note when something had to be left out.
    fn add_to(
        &self,
        rig: &mut Rig,
        mark: &str,
        names: &HashSet<String>,
        room: &mut Room,
    ) -> Result<Option<&'static str>> {
        let mut tracks: Vec<&FormTrack> = Vec::new();
        let mut has_room = true;
        if !names.is_empty() && !self.tracks.is_empty() {
            has_room = take(&mut room.looks, self.tracks.len());
            if has_room {
                tracks.extend(self.tracks.iter().filter(|t| names.contains(&t.name)));
            }
        }
        tracks.retain(|track| {
            let is_kept = take(&mut room.keys, track.keys.len());
            has_room &= is_kept;
            is_kept
        });
        let note = (!has_room).then_some(notes::KEY_MOVEMENTS);
        let plain = self.name.strip_suffix(LOOP).filter(|n| !n.is_empty());
        if rig.clip(mark).is_none() {
            if tracks.is_empty() {
                return Ok(note);
            }
            if rig.add_clip(mark).is_err() {
                return Ok(Some(notes::CLIPS));
            }
            rig.edit_clip(mark, |clip| {
                (clip.rate, clip.length, clip.loops) = (self.rate, self.length.max(1), true);
                Ok(())
            })?;
        }
        // The other reader can have found another rate that fits as well.
        let rate = rig.clip(mark).map_or(self.rate, |c| c.rate);
        let place = |frame: u32| (f64::from(frame) * f64::from(rate) / f64::from(self.rate)).round() as u32;
        for track in &tracks {
            let values: Vec<(u32, f32)> = track.keys.iter().map(|k| (place(k.frame), k.value)).collect();
            rig.add_shape_track(mark, &track.name, &values)?;
            let Some(id) = rig.find_shape(&track.name).map(|s| s.id) else { continue };
            let held: Vec<(u16, u32)> = track.keys.iter().filter(|k| k.is_held).map(|k| (id, place(k.frame))).collect();
            rig.edit_clip(mark, |clip| {
                clip.ease(&held, Easing::Hold);
                Ok(())
            })?;
        }
        let is_closed = tracks.iter().all(|t| t.is_closed);
        rig.edit_clip(mark, |clip| {
            clip.loops = plain.is_some() || clip.loops && is_closed;
            Ok(())
        })?;
        let name = short(plain.unwrap_or(&self.name));
        let name = if name.is_empty() { "clip" } else { name };
        let numbered = (2..).map(|n| format!("{name}_{n}"));
        let free = std::iter::once(name.to_owned()).chain(numbered).find(|n| rig.clip(n).is_none());
        rig.rename_clip(mark, &free.unwrap_or_default())?;
        Ok(note)
    }
}

/// Gives the clips of a project their names and their shape keys.
pub fn finish(model: &mut Imported, clips: &[FormClip]) -> Result {
    let Imported { doc, notes } = model;
    if !add_skeletons(doc, clips) {
        notes.push(notes::MOVEMENTS);
    }
    let mut room = Room { keys: MOST_KEYS, looks: MOST_LOOKS };
    let roots: Vec<ObjectId> = doc.objects().iter().filter(|o| o.rig.is_some()).map(|o| o.id).collect();
    for root in roots {
        let names: HashSet<String> = doc.morph_names(root).into_keys().map(str::to_owned).collect();
        doc.edit_rig(root, |rig| {
            for (i, clip) in clips.iter().enumerate() {
                notes.extend(clip.add_to(rig, &FormClip::mark(i), &names, &mut room)?);
            }
            Ok(())
        })?;
    }
    notes.sort_unstable();
    notes.dedup();
    Ok(())
}

/// Only skeletons have clips, so shapes without one get one with a single bone when their
/// shape keys move. Returns whether that was possible.
fn add_skeletons(doc: &mut Document, clips: &[FormClip]) -> bool {
    let moved: HashSet<&str> = clips.iter().flat_map(|c| &c.tracks).map(|t| t.name.as_str()).collect();
    let free: Vec<ObjectId> = doc
        .objects()
        .iter()
        .filter(|o| o.morphs().iter().any(|k| moved.contains(k.name.as_str())) && doc.rig_of(o.id).is_none())
        .map(|o| o.id)
        .collect();
    if free.is_empty() {
        return true;
    }
    let mut is_done = true;
    for ids in holders(doc, &free) {
        let name = doc.get(ids[0]).map(|o| o.name.clone()).unwrap_or_default();
        if let Err(e) = add_skeleton(doc, &ids, &name) {
            polyonga_core::log::write(format!("skeleton for shape keys of '{name}': {e}"));
            is_done = false;
        }
    }
    is_done
}

fn add_skeleton(doc: &mut Document, ids: &[ObjectId], name: &str) -> Result {
    let root = doc.add_rig(ids, Template::Chain(1), name, &mut Evaluator::default())?;
    let bone = doc.rig_of(root).and_then(|(_, rig)| rig.bones().first()).map(|b| b.id);
    doc.follow(&[root], bone)
}

/// Objects that together hold all of these shapes: one that is above all of them if possible.
fn holders(doc: &Document, shapes: &[ObjectId]) -> Vec<Vec<ObjectId>> {
    let line = |&id: &ObjectId| {
        let above = |&id: &ObjectId| doc.get(id).and_then(|o| o.parent);
        let mut line: Vec<ObjectId> = std::iter::successors(Some(id), above).collect();
        line.reverse();
        line
    };
    let lines: Vec<Vec<ObjectId>> = shapes.iter().map(line).collect();
    let is_free = |id: &ObjectId| doc.subtree(*id).iter().all(|&o| doc.get(o).is_none_or(|o| o.rig.is_none()));
    let shared = lines[0].iter().enumerate().take_while(|(i, id)| lines.iter().all(|l| l.get(*i) == Some(*id))).last();
    if let Some((_, &above)) = shared.filter(|(_, id)| is_free(id)) {
        return vec![vec![above]];
    }
    let mut tops: Vec<ObjectId> = lines.iter().map(|l| l[0]).collect();
    tops.sort_unstable();
    tops.dedup();
    if shared.is_none() && tops.iter().all(is_free) {
        return vec![tops];
    }
    doc.top_level(shapes).into_iter().filter(|id| is_free(id)).map(|id| vec![id]).collect()
}
