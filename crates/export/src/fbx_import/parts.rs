//! Collects what was read in the form of a GLB file.

use crate::glb_import::file::File;
use crate::glb_import::format::{Accessor, Gltf, View};

#[derive(Default)]
pub struct Parts {
    pub gltf: Gltf,
    bin: Vec<u8>,
}

const REAL: u32 = 5126;
const WHOLE: u32 = 5125;

impl Parts {
    pub fn finish(self) -> File {
        File { parts: self.gltf, bin: self.bin }
    }

    /// Adds bytes and returns the number of their view.
    pub fn bytes(&mut self, bytes: impl IntoIterator<Item = u8>) -> usize {
        let byte_offset = self.bin.len();
        self.bin.extend(bytes);
        let byte_length = self.bin.len() - byte_offset;
        self.gltf.buffer_views.push(View { buffer: 0, byte_offset, byte_length, byte_stride: None });
        self.gltf.buffer_views.len() - 1
    }

    fn numbers(&mut self, component_type: u32, kind: &str, size: usize, bytes: impl Iterator<Item = [u8; 4]>) -> usize {
        let view = self.bytes(bytes.flatten());
        let count = self.gltf.buffer_views[view].byte_length / 4 / size;
        let kind = kind.to_owned();
        self.gltf.accessors.push(Accessor {
            buffer_view: Some(view),
            component_type,
            count,
            r#type: kind,
            ..Accessor::default()
        });
        self.gltf.accessors.len() - 1
    }

    /// Adds values of several numbers each and returns the number of their list.
    pub fn reals<const N: usize>(&mut self, values: impl IntoIterator<Item = [f32; N]>) -> usize {
        self.numbers(REAL, kind(N), N, values.into_iter().flatten().map(f32::to_le_bytes))
    }

    pub fn wholes<const N: usize>(&mut self, values: impl IntoIterator<Item = [u32; N]>) -> usize {
        self.numbers(WHOLE, kind(N), N, values.into_iter().flatten().map(u32::to_le_bytes))
    }
}

fn kind(size: usize) -> &'static str {
    match size {
        1 => "SCALAR",
        2 => "VEC2",
        3 => "VEC3",
        4 => "VEC4",
        _ => "MAT4",
    }
}
