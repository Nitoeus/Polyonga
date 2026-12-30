//! Writes surfaces as one text, because lists of numbers would be many times longer.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use glam::Vec3;
use polyonga_geometry::{Face, Mesh};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serializer};

#[derive(Default)]
pub(crate) struct Packer(Vec<u8>);

impl Packer {
    pub fn add(&mut self, number: u32) {
        self.0.extend_from_slice(&number.to_le_bytes());
    }

    pub fn add_float(&mut self, number: f32) {
        self.add(number.to_bits());
    }

    /// Points and faces, without colors.
    pub fn add_mesh(&mut self, mesh: &Mesh) {
        self.add(mesh.positions.len() as u32);
        self.add(mesh.faces.len() as u32);
        mesh.positions.iter().flat_map(|p| p.to_array()).for_each(|n| self.add_float(n));
        mesh.faces.iter().for_each(|f| self.add(f.verts.len() as u32));
        mesh.faces.iter().flat_map(|f| &f.verts).for_each(|&v| self.add(v));
    }

    pub fn write<S: Serializer>(self, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(&BASE64_STANDARD.encode(self.0))
    }
}

pub(crate) struct Unpacker {
    bytes: Vec<u8>,
    at: usize,
}

impl Unpacker {
    pub fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let bytes = BASE64_STANDARD.decode(String::deserialize(from)?).map_err(D::Error::custom)?;
        Ok(Self { bytes, at: 0 })
    }

    pub fn next(&mut self) -> Option<u32> {
        let bytes = self.bytes.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }

    pub fn float(&mut self) -> Option<f32> {
        self.next().map(f32::from_bits)
    }

    /// Length of a list. None can be longer than the text that holds it.
    pub fn count(&mut self) -> Option<usize> {
        self.next().map(|n| n as usize).filter(|&n| n <= self.bytes.len() / 4)
    }

    pub fn list<T>(&mut self, count: usize, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..count).map(|_| one(self)).collect()
    }

    pub fn mesh(&mut self) -> Option<Mesh> {
        let (points, faces) = (self.count()?, self.count()?);
        let positions = self.list(points, |s| Some(Vec3::new(s.float()?, s.float()?, s.float()?)))?;
        let sizes = self.list(faces, Self::count)?;
        let face = |s: &mut Self, size: usize| Some(Face::new(s.list(size, Self::next)?, 0));
        let faces = sizes.into_iter().map(|size| face(self, size)).collect::<Option<_>>()?;
        let mesh = Mesh { positions, faces, ..Mesh::default() };
        mesh.validate().is_ok().then_some(mesh)
    }
}

/// The surface alone, to remember where something was painted.
pub(crate) fn plain(mesh: &Mesh) -> Mesh {
    let faces = mesh.faces.iter().map(|f| Face::new(f.verts.clone(), 0)).collect();
    Mesh { positions: mesh.positions.clone(), faces, ..Mesh::default() }
}
