//! Smallest and largest usable values. Building a shape cuts off what lies outside of them;
//! programs that want to tell about it can ask here first.

use crate::bevel::MAX_ROUNDS;
use crate::edit::{MAX_SLIDE, MeshOp};
use crate::modifiers::Modifier;
use crate::shape::Shape;

/// Name of a setting as in files, with its smallest and largest value.
pub type Limit = (&'static str, f32, f32);

const ANY: f32 = f32::INFINITY;
/// Lengths are at least this many meters.
const THIN: f32 = 0.001;
const ROUNDS: Limit = ("rounds", 1.0, MAX_ROUNDS as f32);

fn length(name: &'static str) -> Limit {
    (name, THIN, ANY)
}

fn around(name: &'static str) -> Limit {
    (name, 3.0, 128.0)
}

impl Shape {
    pub fn limits(&self) -> Vec<Limit> {
        let size = length("size");
        let radius = length("radius");
        let height = length("height");
        match self {
            Self::Box(_) | Self::Wedge(_) => vec![size],
            Self::RoundedBox(s) => vec![size, ("radius", 0.0, s.size.min_element().max(THIN) * 0.5), ROUNDS],
            Self::Cylinder(_) => vec![radius, ("top_radius", 0.0, ANY), height, around("sides")],
            Self::Tube(s) => vec![radius, height, ("thickness", s.radius * 0.02, s.radius * 0.98), around("sides")],
            Self::Sphere(_) => vec![radius, around("segments"), ("rings", 2.0, 64.0), ("coverage", 0.1, 1.0)],
            Self::Icosphere(_) => vec![radius, ("detail", 0.0, 4.0)],
            Self::Capsule(s) => {
                vec![height, ("radius", THIN, s.height * 0.5), around("segments"), ("rings", 1.0, 32.0)]
            }
            Self::Torus(s) => {
                let tube = ("tube", THIN, s.radius * 0.99);
                vec![radius, tube, around("segments"), around("sides"), ("arc", 5.0, 360.0)]
            }
            Self::Roof(_) => vec![size, ("ridge", 0.0, 1.0)],
            Self::Stairs(_) => vec![size, ("steps", 1.0, 64.0)],
            Self::Arch(s) => vec![size, ("thickness", 0.01, s.size.x * 0.475), ("segments", 2.0, 64.0)],
            Self::Rock(_) => vec![radius, ("detail", 0.0, 3.0), ("roughness", 0.0, 0.9)],
            Self::Gear(s) => {
                let depth = ("depth", THIN, s.radius * 0.6);
                let hole = ("hole", 0.0, (s.radius - s.depth.max(THIN)) * 0.9);
                vec![radius, height, ("teeth", 3.0, 64.0), depth, hole]
            }
            Self::Extrude(_) => vec![length("depth"), ("taper", 0.0, ANY)],
            Self::Lathe(_) => vec![around("segments")],
            Self::Pipe(_) => vec![radius, ("end_radius", 0.0, ANY), around("sides")],
            Self::Text(_) => vec![height, length("depth")],
            Self::Mesh(_) => Vec::new(),
        }
    }
}

impl Modifier {
    pub fn limits(&self) -> Vec<Limit> {
        match self {
            Self::Bevel { .. } => vec![("width", 0.0, ANY), ROUNDS],
            Self::Array { .. } | Self::RadialArray { .. } => vec![("count", 1.0, 256.0)],
            Self::Taper { .. } => vec![("amount", 0.0, ANY)],
            Self::Subdivide { .. } => vec![("levels", 0.0, 4.0), ("crease", 0.0, 180.0)],
            Self::Decimate { .. } => vec![("ratio", 0.0, 1.0)],
            Self::Mirror { .. } | Self::Twist { .. } | Self::Bend { .. } | Self::Jitter { .. } => Vec::new(),
        }
    }
}

impl MeshOp {
    pub fn limits(&self) -> Vec<Limit> {
        match self {
            Self::MoveVerts { .. } | Self::TransformVerts { .. } => vec![("radius", 0.0, ANY)],
            Self::BevelVerts { .. } => vec![("width", 0.0, ANY)],
            Self::BevelEdges { .. } => vec![("width", 0.0, ANY), ROUNDS],
            Self::InsetFaces { together: false, .. } => vec![("amount", 0.01, 0.99)],
            Self::LoopCut { .. } => vec![("position", 0.02, 0.98)],
            Self::SlideEdges { .. } => vec![("position", -MAX_SLIDE, MAX_SLIDE)],
            _ => Vec::new(),
        }
    }
}
