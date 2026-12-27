/// RGBA image with straight alpha, 8 bits per channel.
#[derive(Clone, Debug, PartialEq)]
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
        let first = images.first().ok_or("no images to join")?;
        let (w, h) = (first.width, first.height);
        if images.iter().any(|i| (i.width, i.height) != (w, h)) {
            return Err("sprite frames differ in size".into());
        }
        let mut out = Self::new(w * images.len() as u32, h);
        let row = (w * 4) as usize;
        for (i, image) in images.iter().enumerate() {
            for y in 0..h as usize {
                let to = y * row * images.len() + i * row;
                out.rgba[to..to + row].copy_from_slice(&image.rgba[y * row..(y + 1) * row]);
            }
        }
        Ok(out)
    }

    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| format!("could not encode the image: {e}"))?;
        writer.write_image_data(&self.rgba).map_err(|e| format!("could not encode the image: {e}"))?;
        writer.finish().map_err(|e| format!("could not encode the image: {e}"))?;
        Ok(out)
    }
}
