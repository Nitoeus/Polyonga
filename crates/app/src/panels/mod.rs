pub mod chat;
mod inspector;
mod library;
mod mesh_panel;
mod modifiers;
mod outliner;
mod palette;
mod rail;
mod shape_params;
mod tools;
mod top_bar;

pub use inspector::show as inspector;
pub use library::{parts, shapes};
pub use outliner::show as outliner;
pub use palette::show as palette;
pub use rail::show as rail;
pub use tools::show as tools;
pub use top_bar::{show as top_bar, title};
