//! Scene renderer. Draws into textures, so the editor viewport, thumbnails, PNG export
//! and AI previews all share the same code.

pub mod camera;
mod covers;
mod frame_data;
mod ghosts;
pub mod headless;
mod levels;
mod light;
mod meshes;
mod moving;
pub mod pick;
pub mod picture;
mod pipelines;
mod renderer;
mod shadow;
mod sheets;
mod target;
pub mod weights;

pub use camera::{Camera, Projection, Ray};
pub use egui_wgpu::wgpu;
pub use ghosts::Ghost;
pub use light::Light;
pub use renderer::{Backdrop, Frame, Line, Renderer};
pub use sheets::Sheet;
pub use target::Target;
