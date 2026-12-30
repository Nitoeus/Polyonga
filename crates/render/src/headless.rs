use crate::renderer::Renderer;
use egui_wgpu::wgpu::{self, Device, Queue};
use tokio::sync::OnceCell;

/// Stays open until the program ends. Some drivers hang when one thread opens a device while
/// another one closes its own.
static DEVICE: OnceCell<(Device, Queue)> = OnceCell::const_new();

/// Creates a renderer without a window, for tools that run next to the editor.
pub async fn renderer() -> Result<Renderer, String> {
    let (device, queue) = DEVICE.get_or_try_init(open).await?;
    Ok(Renderer::new(device.clone(), queue.clone()))
}

async fn open() -> Result<(Device, Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no usable graphics adapter: {e}"))?;
    adapter
        .request_device(&wgpu::DeviceDescriptor { label: Some("polyonga headless"), ..Default::default() })
        .await
        .map_err(|e| format!("could not open the graphics device: {e}"))
}
