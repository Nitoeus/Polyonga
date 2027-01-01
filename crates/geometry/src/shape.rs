use crate::bevel::bevel;
use crate::lettering::{Letters, letters};
use crate::mesh::Mesh;
use crate::normals::DEFAULT_SMOOTH;
use crate::shared::SharedMesh;
use crate::{extras, primitives, profile};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Declares a parameter struct with defaults, so files and tools may omit any field.
macro_rules! params {
    ($($(#[$doc:meta])* $name:ident { $($(#[$rule:meta])* $field:ident : $ty:ty = $default:expr),* $(,)? })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name { $($(#[$rule])* pub $field: $ty),* }
        impl Default for $name {
            fn default() -> Self { Self { $($field: $default),* } }
        }
    )*};
}

params! {
    BoxShape { size: Vec3 = Vec3::ONE }
    RoundedBox { size: Vec3 = Vec3::ONE, radius: f32 = 0.15, rounds: u32 = 3 }
    Cylinder { radius: f32 = 0.5, top_radius: f32 = 0.5, height: f32 = 1.0, sides: u32 = 12 }
    Tube { radius: f32 = 0.5, thickness: f32 = 0.15, height: f32 = 0.5, sides: u32 = 16 }
    /// `coverage` 1 is a full sphere, 0.5 a dome.
    Sphere { radius: f32 = 0.5, segments: u32 = 12, rings: u32 = 8, coverage: f32 = 1.0 }
    Icosphere { radius: f32 = 0.5, detail: u32 = 1 }
    Capsule { radius: f32 = 0.25, height: f32 = 1.0, segments: u32 = 10, rings: u32 = 3 }
    /// `arc` in degrees; below 360 the ends are capped.
    Torus { radius: f32 = 0.4, tube: f32 = 0.12, segments: u32 = 16, sides: u32 = 8, arc: f32 = 360.0 }
    Wedge { size: Vec3 = Vec3::ONE }
    /// `ridge` is the ridge length relative to depth: 1 gable, 0 pyramid, between is a hip roof.
    Roof { size: Vec3 = Vec3::new(1.0, 0.6, 1.0), ridge: f32 = 1.0 }
    Stairs { size: Vec3 = Vec3::ONE, steps: u32 = 5 }
    Arch { size: Vec3 = Vec3::new(1.2, 1.5, 0.3), thickness: f32 = 0.2, segments: u32 = 8 }
    Rock { radius: f32 = 0.5, detail: u32 = 1, roughness: f32 = 0.25, seed: u32 = 1 }
    Gear { radius: f32 = 0.5, height: f32 = 0.2, teeth: u32 = 10, depth: f32 = 0.12, hole: f32 = 0.15 }
    /// Closed outline in the XY plane, extruded along Z. `taper` scales the front face.
    Extrude { points: Vec<Vec2> = default_outline(), depth: f32 = 0.3, taper: f32 = 1.0 }
    /// Outline of (radius, height) points turned around the Y axis.
    Lathe { points: Vec<Vec2> = default_lathe(), segments: u32 = 12 }
    Pipe { points: Vec<Vec3> = default_path(), radius: f32 = 0.1, end_radius: f32 = 0.1, sides: u32 = 8 }
    /// `height` is that of a capital letter, `detail` the number of lines for each curve.
    Text {
        text: String = "ABC".into(),
        /// Name or file; the usual one if it is empty.
        font: String = String::new(),
        height: f32 = 0.4,
        depth: f32 = 0.05,
        detail: u32 = 2,
        #[serde(skip_serializing_if = "Letters::is_example")]
        letters: Letters = Letters::default(),
    }
}

fn default_outline() -> Vec<Vec2> {
    [[-0.5, 0.0], [0.5, 0.0], [0.5, 0.6], [0.0, 1.0], [-0.5, 0.6]].map(Vec2::from).to_vec()
}

fn default_lathe() -> Vec<Vec2> {
    [[0.0, 0.0], [0.3, 0.0], [0.4, 0.3], [0.15, 0.7], [0.2, 0.9], [0.0, 0.9]].map(Vec2::from).to_vec()
}

fn default_path() -> Vec<Vec3> {
    [[0.0, 0.0, 0.0], [0.0, 0.6, 0.0], [0.4, 0.9, 0.0]].map(Vec3::from).to_vec()
}

/// A parametric shape. Every shape rests on y = 0 and is centered on X and Z.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Shape {
    Box(BoxShape),
    RoundedBox(RoundedBox),
    Cylinder(Cylinder),
    Tube(Tube),
    Sphere(Sphere),
    Icosphere(Icosphere),
    Capsule(Capsule),
    Torus(Torus),
    Wedge(Wedge),
    Roof(Roof),
    Stairs(Stairs),
    Arch(Arch),
    Rock(Rock),
    Gear(Gear),
    Extrude(Extrude),
    Lathe(Lathe),
    Pipe(Pipe),
    Text(Text),
    Mesh(SharedMesh),
}

impl Shape {
    /// One default instance of every parametric shape, for pickers and docs.
    pub fn all() -> Vec<Shape> {
        vec![
            Shape::Box(Default::default()),
            Shape::RoundedBox(Default::default()),
            Shape::Cylinder(Default::default()),
            Shape::Cylinder(Cylinder { top_radius: 0.0, ..Default::default() }),
            Shape::Sphere(Default::default()),
            Shape::Icosphere(Default::default()),
            Shape::Capsule(Default::default()),
            Shape::Torus(Default::default()),
            Shape::Tube(Default::default()),
            Shape::Wedge(Default::default()),
            Shape::Roof(Default::default()),
            Shape::Stairs(Default::default()),
            Shape::Arch(Default::default()),
            Shape::Rock(Default::default()),
            Shape::Gear(Default::default()),
            Shape::Extrude(Default::default()),
            Shape::Lathe(Default::default()),
            Shape::Pipe(Default::default()),
            Shape::Text(Default::default()),
        ]
    }

    /// Stable key used for names and translations.
    pub fn kind(&self) -> &'static str {
        match self {
            Shape::Box(_) => "box",
            Shape::RoundedBox(_) => "rounded_box",
            Shape::Cylinder(c) if c.top_radius <= 0.0 => "cone",
            Shape::Cylinder(_) => "cylinder",
            Shape::Tube(_) => "tube",
            Shape::Sphere(_) => "sphere",
            Shape::Icosphere(_) => "icosphere",
            Shape::Capsule(_) => "capsule",
            Shape::Torus(_) => "torus",
            Shape::Wedge(_) => "wedge",
            Shape::Roof(_) => "roof",
            Shape::Stairs(_) => "stairs",
            Shape::Arch(_) => "arch",
            Shape::Rock(_) => "rock",
            Shape::Gear(_) => "gear",
            Shape::Extrude(_) => "extrude",
            Shape::Lathe(_) => "lathe",
            Shape::Pipe(_) => "pipe",
            Shape::Text(_) => "text",
            Shape::Mesh(_) => "mesh",
        }
    }

    /// Smooth angle of a new shape; 0 is flat.
    pub fn default_smooth(&self) -> f32 {
        if matches!(self, Shape::RoundedBox(_)) { DEFAULT_SMOOTH } else { 0.0 }
    }

    /// Color slots the shape exposes, as translation keys.
    pub fn slots(&self) -> &'static [&'static str] {
        match self {
            Shape::Box(_) | Shape::Extrude(_) | Shape::Gear(_) | Shape::Wedge(_) | Shape::Arch(_) => {
                &["sides", "top", "bottom"]
            }
            Shape::RoundedBox(_) | Shape::Cylinder(_) | Shape::Tube(_) => &["sides", "top", "bottom"],
            Shape::Roof(_) => &["roof", "gable", "bottom"],
            Shape::Text(_) => &["front", "sides"],
            Shape::Stairs(_) => &["sides", "top", "bottom"],
            _ => &["surface"],
        }
    }

    /// Builds the mesh. Out-of-range parameters are clamped to usable values.
    pub fn build(&self) -> Mesh {
        match self {
            Shape::Box(s) => primitives::cuboid(size(s.size)),
            Shape::RoundedBox(s) => {
                let size = size(s.size);
                // Leaves a narrow flat side, which keeps every face usable.
                bevel(&primitives::cuboid(size), s.radius.clamp(0.0, size.min_element() * 0.499), s.rounds)
            }
            Shape::Cylinder(s) => {
                primitives::cylinder(len(s.radius), s.top_radius.max(0.0), len(s.height), sides(s.sides))
            }
            Shape::Tube(s) => {
                let radius = len(s.radius);
                primitives::tube(radius, s.thickness.clamp(radius * 0.02, radius * 0.98), len(s.height), sides(s.sides))
            }
            Shape::Sphere(s) => {
                primitives::sphere(len(s.radius), sides(s.segments), s.rings.clamp(2, 64), s.coverage.clamp(0.1, 1.0))
            }
            Shape::Icosphere(s) => primitives::icosphere(len(s.radius), s.detail.min(4)),
            Shape::Capsule(s) => {
                primitives::capsule(len(s.radius), len(s.height), sides(s.segments), s.rings.clamp(1, 32))
            }
            Shape::Torus(s) => {
                let radius = len(s.radius);
                primitives::torus(
                    radius,
                    s.tube.max(0.001).min(radius * 0.99),
                    sides(s.segments),
                    sides(s.sides),
                    s.arc.clamp(5.0, 360.0),
                )
            }
            Shape::Wedge(s) => extras::wedge(size(s.size)),
            Shape::Roof(s) => extras::roof(size(s.size), s.ridge.clamp(0.0, 1.0)),
            Shape::Stairs(s) => extras::stairs(size(s.size), s.steps.clamp(1, 64)),
            Shape::Arch(s) => extras::arch(size(s.size), s.thickness, s.segments.clamp(2, 64)),
            Shape::Rock(s) => extras::rock(len(s.radius), s.detail.min(3), s.roughness.clamp(0.0, 0.9), s.seed),
            Shape::Gear(s) => extras::gear(len(s.radius), len(s.height), s.teeth.clamp(3, 64), s.depth, s.hole),
            Shape::Extrude(s) => profile::extrude(&s.points, len(s.depth), s.taper.max(0.0)),
            Shape::Lathe(s) => profile::lathe(&s.points, sides(s.segments)),
            Shape::Pipe(s) => profile::pipe(&s.points, len(s.radius), s.end_radius.max(0.0), sides(s.sides)),
            Shape::Text(s) => letters(&s.letters.outlines, len(s.height), len(s.depth)),
            Shape::Mesh(mesh) => Mesh::clone(mesh),
        }
    }
}

fn len(v: f32) -> f32 {
    if v.is_finite() { v.max(0.001) } else { 1.0 }
}

fn size(v: Vec3) -> Vec3 {
    Vec3::new(len(v.x), len(v.y), len(v.z))
}

fn sides(n: u32) -> u32 {
    n.clamp(3, 128)
}
