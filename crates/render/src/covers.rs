//! Pictures in the memory of the graphics card.

use crate::levels::{all, half_size, halve, weigh};
use egui_wgpu::wgpu;
use polyonga_core::geometry::paint::{Area, Pixel};
use polyonga_core::image::Image;
use polyonga_core::{Cover, Picture};
use std::collections::HashMap;
use std::sync::Arc;

/// Renders until an unused picture is dropped.
const LIFETIME: u64 = 240;

struct GpuPicture {
    group: wgpu::BindGroup,
    texture: wgpu::Texture,
    /// All sizes of the picture, once it was patched.
    levels: Vec<Image>,
    last_used: u64,
    /// Keeps the address used as cache key from being reused.
    source: Arc<Picture>,
}

/// Keyed by the address of the picture.
pub struct Covers {
    known: HashMap<usize, GpuPicture>,
    clock: u64,
    /// Lets the colors through, for objects without a picture.
    nothing: wgpu::BindGroup,
    sampler: wgpu::Sampler,
}

impl Covers {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cover sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let (nothing, _) = upload(device, queue, layout, &sampler, &Image::new(1, 1));
        Self { known: HashMap::new(), clock: 0, nothing, sampler }
    }

    /// Starts another frame, which forgets what was not drawn for a long time.
    pub fn begin(&mut self) {
        self.clock += 1;
        self.known.retain(|_, p| self.clock - p.last_used < LIFETIME);
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        picture: &Arc<Picture>,
    ) {
        let entry = self.known.entry(key(picture)).or_insert_with(|| {
            let (group, texture) = upload(device, queue, layout, &self.sampler, &picture.image);
            GpuPicture { group, texture, levels: Vec::new(), last_used: 0, source: picture.clone() }
        });
        entry.last_used = self.clock;
    }

    /// Shows other pixels in an area of a picture that was drawn before.
    pub fn patch(&mut self, queue: &wgpu::Queue, picture: &Arc<Picture>, pixels: &[Pixel], area: Area) {
        let Some(gpu) = self.known.get_mut(&key(picture)) else { return };
        if gpu.levels.is_empty() {
            gpu.levels = levels(&gpu.source.image, gpu.texture.mip_level_count());
        }
        weigh(pixels, &mut gpu.levels[0], area);
        write(queue, &gpu.texture, 0, &gpu.levels[0], area);
        let mut area = area;
        for i in 1..gpu.levels.len() {
            let (large, small) = gpu.levels.split_at_mut(i);
            area = halve(&large[i - 1], &mut small[0], area);
            write(queue, &gpu.texture, i as u32, &small[0], area);
        }
    }

    /// Uses the patched picture for the one that holds the same pixels from now on.
    pub fn hand_over(&mut self, from: &Arc<Picture>, to: &Arc<Picture>) {
        if let Some(mut picture) = self.known.remove(&key(from)) {
            picture.source = to.clone();
            self.known.insert(key(to), picture);
        }
    }

    /// Drops what was patched, so that the picture is shown as it really is.
    pub fn forget(&mut self, picture: &Arc<Picture>) {
        self.known.remove(&key(picture));
    }

    pub fn get(&self, cover: Option<&Cover>) -> &wgpu::BindGroup {
        cover.map_or(&self.nothing, |c| self.picture(&c.picture))
    }

    pub fn picture(&self, picture: &Arc<Picture>) -> &wgpu::BindGroup {
        self.known.get(&key(picture)).map_or(&self.nothing, |p| &p.group)
    }
}

fn key(picture: &Arc<Picture>) -> usize {
    Arc::as_ptr(picture) as usize
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    image: &Image,
) -> (wgpu::BindGroup, wgpu::Texture) {
    let size = wgpu::Extent3d { width: image.width.max(1), height: image.height.max(1), depth_or_array_layers: 1 };
    let count = size.max_mips(wgpu::TextureDimension::D2);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cover"),
        size,
        mip_level_count: count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (i, level) in levels(image, count).iter().enumerate() {
        write(queue, &texture, i as u32, level, all(level));
    }
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cover"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    });
    (group, texture)
}

/// The picture in all its sizes, each half as large as the one before.
fn levels(image: &Image, count: u32) -> Vec<Image> {
    let mut first = image.clone();
    weigh(image.pixels(), &mut first, all(image));
    let mut out = vec![first];
    while out.len() < count as usize {
        let last = &out[out.len() - 1];
        let mut next = half_size(last);
        halve(last, &mut next, all(last));
        out.push(next);
    }
    out
}

fn write(queue: &wgpu::Queue, texture: &wgpu::Texture, mip_level: u32, image: &Image, area: Area) {
    let [x, y] = area.min.map(|v| v as u32);
    let [width, height] = std::array::from_fn(|i| (area.max[i] - area.min[i]) as u32);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { mip_level, origin: wgpu::Origin3d { x, y, z: 0 }, ..texture.as_image_copy() },
        &image.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: u64::from(y * image.width + x) * 4,
            bytes_per_row: Some(image.width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}
