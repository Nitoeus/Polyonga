//! Writes GLB files piece by piece, like other programs do or like nobody should.

use glam::{Mat4, Vec3};
use serde_json::{Value, json};

pub struct Builder {
    pub json: Value,
    pub bin: Vec<u8>,
}

impl Builder {
    pub fn new() -> Self {
        let mut json = json!({ "asset": { "version": "2.0" }, "scenes": [{ "nodes": [0] }] });
        for list in ["nodes", "meshes", "accessors", "bufferViews", "materials", "textures", "images", "skins"] {
            json[list] = json!([]);
        }
        json["animations"] = json!([]);
        Self { json, bin: Vec::new() }
    }

    pub fn add(&mut self, list: &str, value: Value) -> usize {
        let list = self.json[list].as_array_mut().unwrap();
        list.push(value);
        list.len() - 1
    }

    pub fn view(&mut self, bytes: &[u8]) -> usize {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        let start = self.bin.len();
        self.bin.extend(bytes);
        self.add("bufferViews", json!({ "buffer": 0, "byteOffset": start, "byteLength": bytes.len() }))
    }

    pub fn floats(&mut self, kind: &str, numbers: &[f32]) -> usize {
        let size = match kind {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let view = self.view(&bytes);
        self.add(
            "accessors",
            json!({ "bufferView": view, "componentType": 5126, "type": kind, "count": numbers.len() / size }),
        )
    }

    pub fn points(&mut self, points: &[Vec3]) -> usize {
        self.floats("VEC3", &points.iter().flat_map(|p| p.to_array()).collect::<Vec<_>>())
    }

    pub fn matrices(&mut self, matrices: &[Mat4]) -> usize {
        self.floats("MAT4", &matrices.iter().flat_map(|m| m.to_cols_array()).collect::<Vec<_>>())
    }

    pub fn shorts(&mut self, kind: &str, numbers: &[u16]) -> usize {
        let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let view = self.view(&bytes);
        let count = numbers.len() / if kind == "SCALAR" { 1 } else { 4 };
        self.add("accessors", json!({ "bufferView": view, "componentType": 5123, "type": kind, "count": count }))
    }

    /// A square of two triangles with a layout, as shape 0 on node 0.
    pub fn square() -> Self {
        let mut out = Self::new();
        let points = out.points(&[Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y]);
        let layout = out.floats("VEC2", &[0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
        let indices = out.shorts("SCALAR", &[0, 1, 2, 0, 2, 3]);
        out.add(
            "meshes",
            json!({ "name": "square", "primitives": [
                { "attributes": { "POSITION": points, "TEXCOORD_0": layout }, "indices": indices }
            ] }),
        );
        out.add("nodes", json!({ "mesh": 0 }));
        out
    }

    /// Gives the square a material.
    pub fn material(mut self, material: Value) -> Self {
        self.json["meshes"][0]["primitives"][0]["material"] = 0.into();
        self.add("materials", material);
        self
    }

    /// Gives the square a material with a picture.
    pub fn picture(mut self, bytes: &[u8]) -> Self {
        let view = self.view(bytes);
        self.add("images", json!({ "bufferView": view, "name": "photo" }));
        self.add("textures", json!({ "source": 0 }));
        self.material(json!({ "name": "photo", "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }))
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut json = self.json.to_string().into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut bin = self.bin.clone();
        bin.resize(bin.len().next_multiple_of(4), 0);
        let mut out = b"glTF".to_vec();
        for number in [2, 12 + 8 + json.len() + 8 + bin.len(), json.len()] {
            out.extend((number as u32).to_le_bytes());
        }
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }
}
