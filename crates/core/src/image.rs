//! Pictures made of pixels, and PNG files.

use std::io::{Cursor, Write};
use std::path::Path;

/// Longest side of a picture that can be loaded.
pub const MAX_SIDE: u32 = 4096;

/// RGBA image with straight alpha, 8 bits per channel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, rgba: vec![0; (width * height * 4) as usize] }
    }

    /// Places equally sized images side by side.
    pub fn strip(images: &[Image]) -> Result<Self, String> {
        Self::sheet(images, images.len(), 0, [0; 4])
    }

    /// Places equally sized images in rows, with a gap between them.
    pub fn sheet(images: &[Image], columns: usize, gap: usize, color: [u8; 4]) -> Result<Self, String> {
        let first = images.first().ok_or("no images to join")?;
        let (w, h) = (first.width, first.height);
        if images.iter().any(|i| (i.width, i.height) != (w, h)) {
            return Err("sprite frames differ in size".into());
        }
        let [cell_w, cell_h] = first.size().map(|side| side + gap);
        let columns = columns.clamp(1, images.len());
        let size = [columns * cell_w - gap, images.len().div_ceil(columns) * cell_h - gap];
        let mut out = Self::from_pixels(size, &vec![color; size[0] * size[1]]);
        let row = first.size()[0] * 4;
        for (i, image) in images.iter().enumerate() {
            let corner = [i % columns * cell_w, i / columns * cell_h];
            for (y, pixels) in image.rgba.chunks_exact(row).enumerate() {
                let to = ((corner[1] + y) * size[0] + corner[0]) * 4;
                out.rgba[to..to + row].copy_from_slice(pixels);
            }
        }
        Ok(out)
    }

    pub fn from_pixels(size: [usize; 2], pixels: &[[u8; 4]]) -> Self {
        Self { width: size[0] as u32, height: size[1] as u32, rgba: pixels.as_flattened().to_vec() }
    }

    pub fn pixels(&self) -> &[[u8; 4]] {
        self.rgba.as_chunks().0
    }

    /// Columns and rows.
    pub fn size(&self) -> [usize; 2] {
        [self.width as usize, self.height as usize]
    }

    /// Whether nothing of it can be seen.
    pub fn is_clear(&self) -> bool {
        self.pixels().iter().all(|p| p[3] == 0)
    }

    pub fn is_opaque(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255)
    }

    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut writer = encoder(&mut out, self.width, self.height).write_header().map_err(failed)?;
        writer.write_image_data(&self.rgba).map_err(failed)?;
        writer.finish().map_err(failed)?;
        Ok(out)
    }

    /// Reads a PNG file.
    pub fn load(path: &Path) -> Result<Self, String> {
        Self::from_png(&std::fs::read(path).map_err(|e| format!("could not read the picture: {e}"))?)
    }

    pub fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let broken = |e: png::DecodingError| format!("the picture is not a readable PNG file: {e}");
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(broken)?;
        let (width, height) = (reader.info().width, reader.info().height);
        // Checked before any memory is reserved for the pixels.
        if width.max(height) > MAX_SIDE {
            return Err(format!("the picture is too large: {width} × {height} pixels, up to {MAX_SIDE} are possible"));
        }
        let size = reader.output_buffer_size().ok_or("the picture is too large")?;
        let mut pixels = vec![0; size];
        let frame = reader.next_frame(&mut pixels).map_err(broken)?;
        let pixels = &pixels[..frame.buffer_size()];
        let rgba: Vec<u8> = match frame.color_type {
            png::ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::GrayscaleAlpha => {
                pixels.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect()
            }
            png::ColorType::Rgb => pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
            png::ColorType::Rgba => pixels.to_vec(),
            png::ColorType::Indexed => return Err("the picture is not a readable PNG file".into()),
        };
        Ok(Self { width, height, rgba })
    }
}

/// Writes RGBA pixels with 8 bits per channel.
pub fn encoder<W: Write>(out: W, width: u32, height: u32) -> png::Encoder<'static, W> {
    let mut encoder = png::Encoder::new(out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
}

pub fn failed(error: png::EncodingError) -> String {
    format!("could not encode the image: {error}")
}
