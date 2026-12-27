//! Scene renderer. Draws into textures, so the editor viewport, thumbnails, PNG export
//! and AI previews all share the same code.

pub mod camera;
pub mod headless;
pub mod pick;
mod pipelines;
mod renderer;
mod target;

pub use camera::{Camera, Projection, Ray};
pub use egui_wgpu::wgpu;
pub use renderer::{Backdrop, Frame, Line, Renderer};
pub use target::Target;
