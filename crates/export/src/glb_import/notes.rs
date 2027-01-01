//! What a file has, but the project cannot keep.

use std::collections::BTreeSet;

pub const PICTURES: &str = "some pictures could not be read and were left out";
pub const MAPS: &str = "only color pictures were read, not those for bumps, metal and glow";
pub const HOLES: &str = "where pictures are see-through, the color below them shows";
pub const VERTEX_COLORS: &str = "colors of single points were left out";
pub const KEYS: &str = "there were too many shape keys, so some were left out";
pub const KEY_MOVEMENTS: &str = "there were too many movements of shape keys, so some were left out";
pub const FORMS: &str = "changes of the form in animations were left out";
pub const SIZES: &str = "bones that change their size keep it now";
pub const MOVEMENTS: &str = "movements without a skeleton were left out";
pub const LINES: &str = "loose points and lines were left out";
pub const HIDDEN: &str = "invisible shapes were left out";
pub const COLORS: &str = "there were too many colors, so some became similar ones";
pub const CLIPS: &str = "clips that are too long or too many were left out";

pub const CORNERS: &str = "faces with very many corners can look wrong";

/// Every note once.
#[derive(Default)]
pub struct Notes(BTreeSet<&'static str>);

impl Notes {
    pub fn add(&mut self, note: &'static str) {
        self.0.insert(note);
    }

    pub fn add_if(&mut self, is_true: bool, note: &'static str) {
        if is_true {
            self.add(note);
        }
    }

    pub fn list(self) -> Vec<&'static str> {
        self.0.into_iter().collect()
    }
}
