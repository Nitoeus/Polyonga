//! JPEG files, which photos usually are.

use crate::image::Image;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Largest photo that is read. It becomes smaller afterwards.
const MAX_PIXELS: usize = 100_000_000;

pub(crate) fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// Reads a photo. Cameras note how they were held, which `upright` takes into account.
pub(crate) fn read(bytes: &[u8], upright: bool) -> Result<Image, String> {
    let broken = |e: &dyn std::fmt::Display| format!("the picture is not a readable JPEG file: {e}");
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(|e| broken(&e))?;
    let (width, height) = decoder.dimensions().ok_or_else(|| broken(&"it has no size"))?;
    // Checked before any memory is reserved for the pixels.
    if width == 0 || height == 0 {
        return Err(broken(&"it has no size"));
    }
    if width * height > MAX_PIXELS {
        return Err("the picture is too large".into());
    }
    let turn = decoder.exif().filter(|_| upright).and_then(|e| orientation(e)).unwrap_or(1);
    let pixels = decoder.decode().map_err(|e| broken(&e))?;
    if pixels.len() != width * height * 3 {
        return Err(broken(&"its colors are unknown"));
    }
    let rgba = pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
    Ok(turned(Image { width: width as u32, height: height as u32, rgba }, turn))
}

/// How the camera was held, from 1 to 8.
fn orientation(exif: &[u8]) -> Option<u16> {
    const TAG: u16 = 0x0112;
    let is_little = exif.starts_with(b"II");
    let short = |at: usize| {
        let bytes: [u8; 2] = exif.get(at..at + 2)?.try_into().ok()?;
        Some(if is_little { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) })
    };
    let bytes: [u8; 4] = exif.get(4..8)?.try_into().ok()?;
    let start = if is_little { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) } as usize;
    let start = start.checked_add(2).filter(|s| *s < exif.len())?;
    let entries = (0..usize::from(short(start - 2)?)).map(|i| start + i * 12);
    let entry = entries.into_iter().find(|&at| short(at) == Some(TAG))?;
    short(entry + 8).filter(|n| (1..=8).contains(n))
}

fn turned(image: Image, orientation: u16) -> Image {
    if orientation == 1 {
        return image;
    }
    let (w, h) = (image.width as usize, image.height as usize);
    let size = if orientation >= 5 { [h, w] } else { [w, h] };
    let from = image.pixels();
    let mut out = Vec::with_capacity(from.len());
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (x, y) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            out.push(from[y * w + x]);
        }
    }
    Image::from_pixels(size, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exif(value: u8) -> Vec<u8> {
        let mut out = b"MM\0*\0\0\0\x08\0\x02".to_vec();
        out.extend([0x01, 0x0F, 0, 2, 0, 0, 0, 1, 0, 0, 0, 0]);
        out.extend([0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, value, 0, 0]);
        out
    }

    #[test]
    fn reads_how_the_camera_was_held() {
        assert_eq!(orientation(&exif(6)), Some(6));
        assert_eq!(orientation(&exif(9)), None);
        assert_eq!(orientation(b"II*\0\xFF\xFF\xFF\xFF"), None);
        assert_eq!(orientation(b"II"), None);
        let cut = &exif(6)[..24];
        assert_eq!(orientation(cut), None);
    }

    #[test]
    fn turns_pictures_upright() {
        let gray = |n: u8| [n, n, n, 255];
        // Three pixels wide and two high.
        let image = Image::from_pixels([3, 2], &[1, 2, 3, 4, 5, 6].map(gray));
        let read = |turn| {
            let out = turned(image.clone(), turn);
            (out.size(), out.pixels().iter().map(|p| p[0]).collect::<Vec<_>>())
        };
        assert_eq!(read(3), ([3, 2], vec![6, 5, 4, 3, 2, 1]));
        assert_eq!(read(6), ([2, 3], vec![4, 1, 5, 2, 6, 3]));
        assert_eq!(read(8), ([2, 3], vec![3, 6, 2, 5, 1, 4]));
        assert_eq!(read(5), ([2, 3], vec![1, 4, 2, 5, 3, 6]));
    }
}
