use crate::renderer::Renderer;
use egui_wgpu::wgpu;

/// Creates a renderer without a window, for tools that run next to the editor.
pub async fn renderer() -> Result<Renderer, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no usable graphics adapter: {e}"))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor { label: Some("polyonga headless"), ..Default::default() })
        .await
        .map_err(|e| format!("could not open the graphics device: {e}"))?;
    Ok(Renderer::new(device, queue))
}
