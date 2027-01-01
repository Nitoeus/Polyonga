//! Names that game engines understand.

use crate::options::Engine;
use polyonga_core::Clip;
use std::collections::HashSet;

#[derive(Default)]
pub struct Names {
    engine: Engine,
    used: HashSet<String>,
    clips: HashSet<String>,
}

impl Names {
    pub fn new(engine: Engine) -> Self {
        Self { engine, ..Self::default() }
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

    /// The name of a clip in the file. Several models can have one of the same name.
    pub fn take_clip(&mut self, clip: &Clip, model: &str) -> String {
        // Godot repeats clips with this ending. Nothing else in a file can tell that.
        let ending = if self.engine == Engine::Godot && clip.loops { "-loop" } else { "" };
        let plain = format!("{}{ending}", clip.name);
        let name = if self.clips.contains(&plain) { format!("{} ({model}){ending}", clip.name) } else { plain };
        self.clips.insert(name.clone());
        name
    }
}
