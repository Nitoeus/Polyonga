//! Choices for exported files.

use serde::{Deserialize, Serialize};

/// Most versions with fewer triangles that a model can get.
pub const MAX_LEVELS: u32 = 3;

/// Program that a file is made for. Decides about names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    #[default]
    Any,
    Unity,
    Unreal,
    Godot,
}

impl Engine {
    pub const ALL: [Self; 4] = [Self::Any, Self::Unity, Self::Unreal, Self::Godot];

    pub fn id(self) -> &'static str {
        ["any", "unity", "unreal", "godot"][self as usize]
    }
}

/// Place of the model that becomes the origin of the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pivot {
    /// The origin of the project.
    #[default]
    Keep,
    /// The middle of the side that it stands on.
    Bottom,
    Center,
}

impl Pivot {
    pub const ALL: [Self; 3] = [Self::Keep, Self::Bottom, Self::Center];

    pub fn id(self) -> &'static str {
        ["keep", "bottom", "center"][self as usize]
    }
}

/// Simple shapes that games use to find out what touches what.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Collision {
    #[default]
    None,
    Box,
    Convex,
}

impl Collision {
    pub const ALL: [Self; 3] = [Self::None, Self::Box, Self::Convex];

    pub fn id(self) -> &'static str {
        ["none", "box", "convex"][self as usize]
    }
}

/// How a GLB or FBX file is written. Other formats only contain the surface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub engine: Engine,
    /// Writes skeletons with their weights and clips, and the model at rest. Without them it
    /// is written in its current pose, like in all formats that know no skeletons.
    pub skeleton: bool,
    /// Makes one mesh of everything, and one of each model with a skeleton.
    pub merge: bool,
    pub pivot: Pivot,
    pub scale: f32,
    /// Files with fewer triangles for a look from far away, each with half of the one before.
    pub levels: u32,
    pub collision: Collision,
    /// A merged model gets one collision shape for each of its parts instead of a single one.
    pub collision_parts: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            engine: Engine::Any,
            skeleton: true,
            merge: false,
            pivot: Pivot::Keep,
            scale: 1.0,
            levels: 0,
            collision: Collision::None,
            collision_parts: true,
        }
    }
}

impl Options {
    /// Good choices for one model in a program.
    pub fn preset(engine: Engine) -> Self {
        if engine == Engine::Any {
            return Self::default();
        }
        // The others make versions for far away on their own.
        let levels = if engine == Engine::Unity { 2 } else { 0 };
        let (pivot, collision) = (Pivot::Bottom, Collision::Convex);
        Self { engine, merge: true, pivot, levels, collision, ..Self::default() }
    }

    /// Repairs values that were changed by hand.
    pub fn check(mut self) -> Self {
        self.scale = if self.scale.is_finite() { self.scale.clamp(0.001, 1000.0) } else { 1.0 };
        self.levels = self.levels.min(MAX_LEVELS);
        self
    }
}

/// What ended up in a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub triangles: usize,
    pub bones: usize,
    pub clips: usize,
    /// Triangles of the files for a look from far away.
    pub levels: Vec<usize>,
    /// Collision shapes.
    pub bodies: usize,
}
