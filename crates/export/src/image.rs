use std::io::{self, Write};
use std::sync::{Arc, Mutex, PoisonError};

pub use polyonga_core::image::Image;
use polyonga_core::image::{encoder, failed};

/// Bytes that can still be read after the encoder is gone.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Animated PNG that repeats forever. Programs without animation show its first picture.
pub struct Animation {
    writer: png::Writer<Shared>,
    out: Shared,
}

impl Animation {
    pub fn new(size: [u32; 2], frames: u32, per_second: u16) -> Result<Self, String> {
        let out = Shared::default();
        let mut encoder = encoder(out.clone(), size[0], size[1]);
        encoder.set_animated(frames, 0).map_err(failed)?;
        encoder.validate_sequence(true);
        encoder.set_frame_delay(1, per_second).map_err(failed)?;
        Ok(Self { writer: encoder.write_header().map_err(failed)?, out })
    }

    pub fn add(&mut self, rgba: &[u8]) -> Result<(), String> {
        self.writer.write_image_data(rgba).map_err(failed)
    }

    /// The finished file; fails when pictures are missing.
    pub fn finish(self) -> Result<Vec<u8>, String> {
        self.writer.finish().map_err(failed)?;
        Ok(std::mem::take(&mut *self.out.0.lock().unwrap_or_else(PoisonError::into_inner)))
    }
}
