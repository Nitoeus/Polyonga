//! Opens a GLB file and reads its numbers. Nothing in it is trusted.

use super::format::{Accessor, Gltf, Sparse};
use glam::{Mat4, Vec3};

pub type Result<T = ()> = std::result::Result<T, String>;

pub fn damaged(what: &str) -> String {
    format!("the GLB file is damaged: {what}")
}

/// Extensions that change nothing here, or that are read.
const KNOWN: [&str; 6] = [
    "KHR_texture_transform",
    "KHR_mesh_quantization",
    "KHR_lights_punctual",
    // Their pictures are left out.
    "KHR_texture_basisu",
    "EXT_texture_webp",
    "EXT_texture_avif",
];

pub struct File {
    pub parts: Gltf,
    pub bin: Vec<u8>,
}

impl File {
    pub fn new(bytes: &[u8]) -> Result<Self> {
        let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize);
        if !bytes.starts_with(b"glTF") {
            return Err("this is not a GLB file".into());
        }
        if number(4) != Some(2) {
            return Err("only GLB files of version 2 can be read".into());
        }
        let (mut json, mut bin) = (None, None);
        let mut at = 12;
        while let (Some(length), Some(kind)) = (number(at), bytes.get(at + 4..at + 8)) {
            let end = (at + 8).checked_add(length).ok_or_else(|| damaged("a part is too long"))?;
            let part = bytes.get(at + 8..end).ok_or_else(|| damaged("its end is missing"))?;
            match kind {
                b"JSON" if json.is_none() => json = Some(part),
                b"BIN\0" if bin.is_none() => bin = Some(part),
                _ => {}
            }
            at = end;
        }
        let json = json.ok_or_else(|| damaged("its description is missing"))?;
        let mut parts: Gltf = serde_json::from_slice(json).map_err(|e| damaged(&e.to_string()))?;
        for name in &parts.extensions_required {
            if name.contains("compression") {
                return Err("the model is compressed; save it again without compression".into());
            }
            if !KNOWN.contains(&name.as_str()) && !name.starts_with("KHR_materials_") {
                return Err(format!("the model needs an extension that cannot be read: {name}"));
            }
        }
        parts.animations.retain(|a| !a.channels.is_empty());
        Ok(Self { parts, bin: bin.unwrap_or_default().to_vec() })
    }

    /// Bytes of a view, and the distance between its values when it has one.
    pub fn view(&self, index: usize) -> Result<(&[u8], Option<usize>)> {
        let view = self.parts.buffer_views.get(index).ok_or_else(|| damaged("a view is missing"))?;
        if view.buffer != 0 {
            return Err("the model needs other files; save it as a single GLB file".into());
        }
        let end = view.byte_offset.checked_add(view.byte_length);
        let bytes = end.and_then(|end| self.bin.get(view.byte_offset..end));
        Ok((bytes.ok_or_else(|| damaged("a view is too long"))?, view.byte_stride.filter(|&s| s > 0)))
    }

    /// Calls `found` with the bytes of the first `length` values. Lists without bytes of their
    /// own are full of zeros.
    fn each(
        &self,
        accessor: &Accessor,
        length: usize,
        kinds: &[(&str, usize)],
        mut found: impl FnMut(&[u8]),
    ) -> Result {
        let kind = kinds.iter().find(|k| k.0 == accessor.r#type);
        let &(_, count) = kind.ok_or_else(|| damaged("numbers have the wrong kind"))?;
        let size = width(accessor.component_type)? * count;
        let own = accessor.buffer_view.map(|view| self.view(view)).transpose()?;
        let others = accessor.sparse.as_ref().map(|s| self.sparse(s, accessor.count, length, size)).transpose()?;
        let mut others = others.unwrap_or_default().into_iter().peekable();
        let zeros = vec![0; size];
        for i in 0..length {
            let value = match own {
                Some((bytes, stride)) => value_at(bytes, accessor.byte_offset, stride.unwrap_or(size), i, size)?,
                None => &zeros[..],
            };
            found(others.next_if(|other| other.0 == i).map_or(value, |other| other.1));
        }
        Ok(())
    }

    /// Values that stand in place of the first `length` others, with their numbers there.
    fn sparse(&self, list: &Sparse, count: usize, length: usize, size: usize) -> Result<Vec<(usize, &[u8])>> {
        let ((places, _), (values, _)) = (self.view(list.indices.buffer_view)?, self.view(list.values.buffer_view)?);
        let width = width(list.indices.component_type)?;
        let mut out: Vec<(usize, &[u8])> = Vec::new();
        for i in 0..list.count {
            let place = whole(value_at(places, list.indices.byte_offset, width, i, width)?) as usize;
            if place >= count || out.last().is_some_and(|last| last.0 >= place) {
                return Err(damaged("numbers are in the wrong order"));
            }
            if place >= length {
                break;
            }
            out.push((place, value_at(values, list.values.byte_offset, size, i, size)?));
        }
        Ok(out)
    }

    /// Makes sure that a list has bytes, so that its length is not just a claim.
    fn is_real(accessor: &Accessor) -> Result {
        match (accessor.buffer_view, &accessor.sparse) {
            (Some(_), _) => Ok(()),
            (None, Some(_)) => Err("the model stores its numbers in a way that cannot be read".into()),
            (None, None) => Err(damaged("numbers are missing")),
        }
    }

    fn accessor(&self, index: usize) -> Result<&Accessor> {
        self.parts.accessors.get(index).ok_or_else(|| damaged("numbers are missing"))
    }

    pub fn count(&self, index: usize) -> Result<usize> {
        Ok(self.accessor(index)?.count)
    }

    /// Numbers of an accessor that has one of these kinds, such as `VEC3`.
    pub fn numbers(&self, index: usize, kinds: &[(&str, usize)]) -> Result<Vec<f32>> {
        let accessor = self.accessor(index)?;
        Self::is_real(accessor)?;
        self.first_numbers(accessor, accessor.count, kinds)
    }

    fn first_numbers(&self, accessor: &Accessor, length: usize, kinds: &[(&str, usize)]) -> Result<Vec<f32>> {
        let mut out = Vec::new();
        let size = width(accessor.component_type)?;
        self.each(accessor, length, kinds, |value| {
            out.extend(value.chunks_exact(size).map(|n| number(n, accessor.component_type, accessor.normalized)));
        })?;
        if out.iter().any(|n| !n.is_finite() || n.abs() > 1e9) {
            return Err(damaged("a number is too large"));
        }
        Ok(out)
    }

    pub fn vectors(&self, index: usize) -> Result<Vec<Vec3>> {
        Ok(self.numbers(index, &[("VEC3", 3)])?.as_chunks::<3>().0.iter().map(|&v| Vec3::from(v)).collect())
    }

    /// Ways of the first points of a shape. They may be all zero, or only tell the others.
    pub fn moves(&self, index: usize, points: usize) -> Result<Vec<Vec3>> {
        let accessor = self.accessor(index)?;
        if accessor.count < points {
            return Err(damaged("numbers are missing"));
        }
        let numbers = self.first_numbers(accessor, points, &[("VEC3", 3)])?;
        // There are two zeros, which are the same place.
        Ok(numbers.as_chunks::<3>().0.iter().map(|&v| Vec3::from(v) + Vec3::ZERO).collect())
    }

    pub fn matrices(&self, index: usize) -> Result<Vec<Mat4>> {
        Ok(self.numbers(index, &[("MAT4", 16)])?.as_chunks::<16>().0.iter().map(Mat4::from_cols_array).collect())
    }

    /// Whole numbers, which can be too large for [`Self::numbers`].
    pub fn indices(&self, index: usize, kind: (&str, usize)) -> Result<Vec<u32>> {
        let accessor = self.accessor(index)?;
        Self::is_real(accessor)?;
        let size = width(accessor.component_type)?;
        let mut out = Vec::new();
        self.each(accessor, accessor.count, &[kind], |value| out.extend(value.chunks_exact(size).map(whole)))?;
        Ok(out)
    }
}

/// Bytes of one value of a list that begins at `start`.
fn value_at(bytes: &[u8], start: usize, stride: usize, i: usize, size: usize) -> Result<&[u8]> {
    let start = i.checked_mul(stride).and_then(|s| s.checked_add(start));
    let value = start.and_then(|s| bytes.get(s..s.checked_add(size)?));
    value.ok_or_else(|| damaged("numbers are missing"))
}

fn whole(bytes: &[u8]) -> u32 {
    bytes.iter().rev().fold(0, |sum, &byte| (sum << 8) | u32::from(byte))
}

fn width(component: u32) -> Result<usize> {
    match component {
        5120 | 5121 => Ok(1),
        5122 | 5123 => Ok(2),
        5125 | 5126 => Ok(4),
        _ => Err(damaged("numbers have the wrong kind")),
    }
}

fn number(bytes: &[u8], component: u32, is_part: bool) -> f32 {
    let (value, whole) = match (component, bytes) {
        (5120, &[a]) => (f32::from(a as i8), 127.0),
        (5121, &[a]) => (f32::from(a), 255.0),
        (5122, &[a, b]) => (f32::from(i16::from_le_bytes([a, b])), 32767.0),
        (5123, &[a, b]) => (f32::from(u16::from_le_bytes([a, b])), 65535.0),
        (5125, &[a, b, c, d]) => (u32::from_le_bytes([a, b, c, d]) as f32, 1.0),
        (_, &[a, b, c, d]) => return f32::from_le_bytes([a, b, c, d]),
        _ => return f32::NAN,
    };
    if is_part { (value / whole).max(-1.0) } else { value }
}
