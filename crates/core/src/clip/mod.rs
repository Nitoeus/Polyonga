//! Animations of a skeleton. A clip holds keys for some bones and shape keys; the others are
//! at rest.

mod edit;
mod in_rig;
mod seam;
mod starters;
mod track;

pub use seam::Seam;
pub use starters::Starter;
pub use track::{Easing, Key, Track};

use crate::rig::{BoneId, Rig};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

type Result<T = ()> = std::result::Result<T, String>;

/// Longest clip in frames.
pub const MAX_LENGTH: u32 = 10_000;
/// Most frames in a second.
pub const MAX_RATE: u32 = 120;
const MAX_CLIPS: usize = 200;

/// A key by its bone or shape key and its frame.
pub type KeyId = (BoneId, u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub name: String,
    /// Frames in a second.
    pub rate: u32,
    /// The last frame. In a clip that repeats, it is the first one again.
    pub length: u32,
    #[serde(default)]
    pub loops: bool,
    /// Bones with keys, each once and never without any.
    #[serde(default)]
    tracks: Vec<Track>,
}

impl Clip {
    pub fn new(name: &str) -> Self {
        Self { name: name.into(), rate: 30, length: 30, loops: true, tracks: Vec::new() }
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn track(&self, bone: BoneId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.bone == bone)
    }

    /// Track of a shape key. One whose keys all come after the end does not play.
    pub fn shape_track(&self, shape: BoneId) -> Option<&Track> {
        self.track(shape).filter(|t| t.keys().first().is_some_and(|k| k.frame <= self.length))
    }

    /// All keys, also those after the end, which are kept for when the clip gets longer again.
    pub fn keys(&self) -> impl Iterator<Item = KeyId> {
        self.tracks.iter().flat_map(|t| t.keys().iter().map(|k| (t.bone, k.frame)))
    }

    pub fn seconds(&self) -> f32 {
        self.length as f32 / self.rate as f32
    }

    pub(crate) fn size(&self) -> usize {
        self.tracks.iter().map(|t| size_of::<Track>() + size_of_val(t.keys())).sum()
    }

    /// Checks clips that come from files or tools.
    fn validate(&self, rig: &Rig) -> Result {
        if !(1..=MAX_RATE).contains(&self.rate) || !(1..=MAX_LENGTH).contains(&self.length) {
            return Err(format!("a clip has 1 to {MAX_RATE} frames per second and 1 to {MAX_LENGTH} frames"));
        }
        let mut bones = HashSet::new();
        if !self.tracks.iter().all(|t| t.is_sound() && rig.name_of(t.bone).is_some() && bones.insert(t.bone)) {
            return Err(format!("the clip '{}' is damaged", self.name));
        }
        Ok(())
    }
}
