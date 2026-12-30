//! Names that game engines understand.

use crate::options::Engine;
use polyonga_core::Clip;
use std::collections::HashSet;

#[derive(Default)]
pub struct Names {
    engine: Engine,
    used: HashSet<String>,
}

impl Names {
    pub fn new(engine: Engine) -> Self {
        Self { engine, used: HashSet::new() }
    }

    /// The name of an object in the file. Engines find collision shapes by the name of
    /// their mesh, so it may only exist once there.
    pub fn take(&mut self, name: &str) -> String {
        if self.engine == Engine::Any {
            return name.to_owned();
        }
        let is_fine = |c: char| c.is_alphanumeric() || c == '_';
        let clean: String = name.trim().chars().map(|c| if is_fine(c) { c } else { '_' }).collect();
        let clean = if clean.is_empty() { "object".to_owned() } else { clean };
        let mut out = clean.clone();
        let mut number = 2;
        while !self.used.insert(out.to_lowercase()) {
            out = format!("{clean}_{number}");
            number += 1;
        }
        out
    }

    /// Godot repeats clips with a certain ending. Nothing else in a file can tell that.
    pub fn clip_ending(&self, clip: &Clip) -> &'static str {
        if self.engine == Engine::Godot && clip.loops { "-loop" } else { "" }
    }
}
