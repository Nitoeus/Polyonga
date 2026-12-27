//! Scene model shared by the editor, the exporters and the AI tools.

pub mod document;
pub mod eval;
pub mod library;
pub mod log;
pub mod object;
pub mod palette;
pub mod paths;
pub mod project;
pub mod session;
pub mod spec;
pub mod text;
mod transfer;

pub use document::Document;
pub use eval::{Evaluated, Evaluator, Instance};
pub use object::{BooleanRef, Object, ObjectId, ObjectModifier, Transform};
pub use palette::{Palette, Swatch};
pub use polyonga_geometry as geometry;
pub use session::Session;
pub use spec::ObjectSpec;
pub use text::{Lang, LocalText};
