//! Shape keys: other places and normals for the points of a mesh, and how clips mix them.

use super::writer::Writer;
use crate::curve::Curve;
use crate::keys::Joined;
use crate::model::{Key, Part, Piece};
use crate::skeleton::moments;
use glam::Vec3;
use polyonga_core::morph::clean_value;
use polyonga_core::{Clip, Rig};
use serde_json::{Value, json};

/// The shape keys of all pieces of one mesh, which every material of it has to list.
pub(super) struct Forms(Vec<Joined>);

/// How a shape key moves the points and turns their normals.
#[derive(Clone, Default)]
pub(super) struct Ways {
    pub moves: Vec<Vec3>,
    pub turns: Vec<Vec3>,
}

impl Forms {
    pub fn of(pieces: &[Piece]) -> Self {
        Self(Joined::of(pieces))
    }

    /// The same keys as a part has them. Most parts of a merged model have none.
    pub fn keys<'a>(&self, part: &'a Part) -> Vec<Option<&'a Key>> {
        self.0.iter().map(|form| part.keys.iter().find(|k| form.has(k))).collect()
    }

    /// Writes names and values into a mesh. Files have no other place for the names.
    pub fn describe(&self, mesh: &mut Value) {
        if !self.0.is_empty() {
            mesh["weights"] = self.0.iter().map(|f| f.value).collect();
            mesh["extras"] = json!({ "targetNames": self.0.iter().map(|f| &f.name).collect::<Vec<_>>() });
        }
    }

    /// Whether any clip of a skeleton changes them.
    pub fn is_moved(&self, rig: &Rig) -> bool {
        self.0.iter().any(|f| rig.find_shape(&f.own).is_some())
    }

    /// All values at every frame. Keys without a track keep their own.
    pub fn measure(&self, rig: &Rig, clip: &Clip) -> Curve<Vec<f32>> {
        let track = |form: &Joined| clip.shape_track(rig.find_shape(&form.own)?.id);
        let tracks: Vec<_> = self.0.iter().map(track).collect();
        let at = |frame: f32| {
            let value = |t: &polyonga_core::clip::Track| clean_value(t.at(frame, clip.length, clip.loops).1.x);
            tracks.iter().zip(&self.0).map(|(track, form)| track.map_or(form.value, value)).collect()
        };
        moments(clip, tracks.iter().copied().flatten()).into_iter().map(|frame| (frame, at(frame))).collect()
    }
}

impl Writer {
    pub(super) fn target(&mut self, ways: &Ways) -> Value {
        json!({ "POSITION": self.directions(&ways.moves), "NORMAL": self.directions(&ways.turns) })
    }

    /// A list of directions. Most keys only change a few materials, so the others share zeros.
    fn directions(&mut self, ways: &[Vec3]) -> usize {
        if ways.iter().any(|w| *w != Vec3::ZERO) {
            return self.positions(ways);
        }
        if let Some(&known) = self.zeros.get(&ways.len()) {
            return known;
        }
        let new = self.positions(&vec![Vec3::ZERO; ways.len()]);
        self.zeros.insert(ways.len(), new);
        new
    }
}
