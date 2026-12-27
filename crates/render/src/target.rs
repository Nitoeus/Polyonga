use egui_wgpu::wgpu;

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SAMPLES: u32 = 4;
const BYTES_PER_PIXEL: u32 = 4;

/// Off-screen image with multisampling and depth.
pub struct Target {
    pub size: [u32; 2],
    texture: wgpu::Texture,
    /// The finished image as plain values, which is how egui wants to sample it.
    pub sample_view: wgpu::TextureView,
    pub(crate) resolve_view: wgpu::TextureView,
    pub(crate) color_view: wgpu::TextureView,
    pub(crate) depth_view: wgpu::TextureView,
}

impl Target {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let limit = device.limits().max_texture_dimension_2d;
        let size = size.map(|s| s.clamp(1, limit));
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let create = |label, format, samples, usage, view_formats: &[wgpu::TextureFormat]| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let texture = create(
            "scene",
            wgpu::TextureFormat::Rgba8Unorm,
            1,
            attachment | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            &[COLOR_FORMAT],
        );
        let resolve_view =
            texture.create_view(&wgpu::TextureViewDescriptor { format: Some(COLOR_FORMAT), ..Default::default() });
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        Self {
            size,
            sample_view: texture.create_view(&Default::default()),
            resolve_view,
            color_view: view(create("scene msaa", COLOR_FORMAT, SAMPLES, attachment, &[])),
            depth_view: view(create("scene depth", DEPTH_FORMAT, SAMPLES, attachment, &[])),
            texture,
        }
    }

    pub fn aspect(&self) -> f32 {
        self.size[0] as f32 / self.size[1] as f32
    }

    /// Copies the image back as RGBA rows with straight alpha.
    pub fn read(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Vec<u8>, String> {
        let [width, height] = self.size;
        let row = width * BYTES_PER_PIXEL;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: None },
            },
            self.texture.size(),
        );
        queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            // The receiver only disappears when this function already returned an error.
            let _ = sender.send(result);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("the GPU did not answer: {e}"))?;
        receiver
            .recv()
            .map_err(|e| format!("the GPU did not answer: {e}"))?
            .map_err(|e| format!("could not read the image: {e}"))?;
        let mapped = buffer.slice(..).get_mapped_range().map_err(|e| format!("could not read the image: {e}"))?;
        let mut out = Vec::with_capacity((row * height) as usize);
        for line in mapped.chunks(padded as usize) {
            out.extend_from_slice(&line[..row as usize]);
        }
        out.as_chunks_mut().0.iter_mut().for_each(unpremultiply);
        Ok(out)
    }
}

/// The renderer blends premultiplied linear colors; image files store straight sRGB.
fn unpremultiply(pixel: &mut [u8; 4]) {
    let alpha = f32::from(pixel[3]) / 255.0;
    if alpha == 0.0 || alpha == 1.0 {
        return;
    }
    for c in &mut pixel[..3] {
        let s = f32::from(*c) / 255.0;
        let linear = if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) };
        let straight = (linear / alpha).min(1.0);
        let s = if straight <= 0.003_130_8 { straight * 12.92 } else { 1.055 * straight.powf(1.0 / 2.4) - 0.055 };
        *c = (s * 255.0).round() as u8;
    }
}
