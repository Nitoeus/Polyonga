//! Shape keys of several shapes that become one mesh.

use crate::model::{Key, Piece};
use polyonga_core::morph::clean_value;
use std::collections::HashSet;

/// A shape key of a mesh. Keys of several shapes are one when they have the same name and value.
/// A mesh has only one value for each key, so the others get names of their own.
pub(crate) struct Joined {
    /// Name in the file.
    pub name: String,
    /// Name in the project, by which clips find it.
    pub own: String,
    pub value: f32,
}

impl Joined {
    pub fn of(pieces: &[Piece]) -> Vec<Self> {
        let all = || pieces.iter().flat_map(|p| &p.part.keys);
        let mut names: HashSet<String> = all().map(|k| k.name.clone()).collect();
        let (mut known, mut met) = (HashSet::new(), HashSet::new());
        // Zero can have a sign.
        let new = all().filter(|k| known.insert((&k.name, (clean_value(k.value) + 0.0).to_bits())));
        let one = |key: &Key| {
            let own = key.name.clone();
            let name = if met.insert(own.clone()) { own.clone() } else { free(&own, &mut names) };
            Self { name, own, value: clean_value(key.value) }
        };
        new.map(one).collect()
    }

    /// Whether the key of a shape is a part of this one.
    pub fn has(&self, key: &Key) -> bool {
        self.own == key.name && self.value == clean_value(key.value)
    }
}

/// The name with a number that no other key has.
fn free(name: &str, names: &mut HashSet<String>) -> String {
    let mut number = 2;
    loop {
        let new = format!("{name}_{number}");
        if names.insert(new.clone()) {
            return new;
        }
        number += 1;
    }
}
