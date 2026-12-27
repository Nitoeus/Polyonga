//! Polygon mesh toolkit: parametric shapes, modifiers, booleans and mesh editing.

pub mod bevel;
pub mod cleanup;
pub mod csg;
pub mod edit;
pub mod extras;
pub mod mesh;
pub mod modifiers;
pub mod primitives;
pub mod profile;
pub mod shape;
pub mod topology;
pub mod triangulate;

pub use csg::BooleanOp;
pub use edit::{EditResult, MeshOp};
pub use glam;
pub use mesh::{Bounds, DIRECT_SWATCH, Face, Mesh};
pub use modifiers::{Axis, Modifier};
pub use shape::Shape;
