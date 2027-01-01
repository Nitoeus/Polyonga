//! Collects the parts of a file: numbers go into one block of bytes, the rest into lists.

use crate::names::Names;
use crate::options::Engine;
use glam::Vec3;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const FLOAT: u32 = 5126;
pub(super) const UNSIGNED_INT: u32 = 5125;
pub(super) const UNSIGNED_BYTE: u32 = 5121;
pub(super) const ARRAY_BUFFER: u32 = 34962;
pub(super) const ELEMENT_ARRAY_BUFFER: u32 = 34963;

#[derive(Default)]
pub(super) struct Writer {
    pub bin: Vec<u8>,
    pub views: Vec<Value>,
    pub accessors: Vec<Value>,
    pub materials: Vec<Value>,
    pub material_index: BTreeMap<(u16, Option<usize>), usize>,
    pub images: Vec<Value>,
    /// Pictures that are see-through get one copy for every color below them.
    pub image_index: BTreeMap<(usize, Option<u16>), usize>,
    pub meshes: Vec<Value>,
    pub nodes: Vec<Value>,
    pub skins: Vec<Value>,
    pub animations: Vec<Value>,
    pub hidden: Option<usize>,
    /// Lists of directions that are all zero, by their length.
    pub zeros: BTreeMap<usize, usize>,
    pub names: Names,
}

impl Writer {
    pub(super) fn new(engine: Engine) -> Self {
        Self { names: Names::new(engine), ..Self::default() }
    }

    pub(super) fn vectors(&mut self, values: &[Vec3]) -> usize {
        let numbers: Vec<f32> = values.iter().flat_map(|v| v.to_array()).collect();
        self.floats(&numbers, "VEC3", values.len(), Some(ARRAY_BUFFER))
    }

    pub(super) fn floats(&mut self, values: &[f32], kind: &str, count: usize, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.accessor(&bytes, FLOAT, kind, count, target)
    }

    /// Adds `count` values of one kind. Each of them has 4 bytes or a multiple of it.
    pub(super) fn accessor(
        &mut self,
        bytes: &[u8],
        component: u32,
        kind: &str,
        count: usize,
        target: Option<u32>,
    ) -> usize {
        let mut view = json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len() });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.views.push(view);
        self.bin.extend_from_slice(bytes);
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": component, "count": count, "type": kind,
        }));
        self.accessors.len() - 1
    }

    /// The finished file.
    pub(super) fn finish(self, name: &str, roots: &[usize]) -> Result<Vec<u8>, String> {
        let mut json = json!({
            "asset": { "version": "2.0", "generator": "polyonga" },
            "scene": 0,
            "scenes": [{ "name": name, "nodes": roots }],
            "nodes": self.nodes,
            "meshes": self.meshes,
            "materials": self.materials,
            "accessors": self.accessors,
            "bufferViews": self.views,
            "buffers": [{ "byteLength": self.bin.len() }],
        });
        if !self.images.is_empty() {
            const LINEAR: u32 = 9729;
            const LINEAR_MIPMAP_LINEAR: u32 = 9987;
            let textures: Vec<_> = (0..self.images.len()).map(|i| json!({ "sampler": 0, "source": i })).collect();
            json["samplers"] = json!([{ "magFilter": LINEAR, "minFilter": LINEAR_MIPMAP_LINEAR }]);
            json["textures"] = json!(textures);
            json["images"] = json!(self.images);
        }
        // Empty lists are not allowed.
        for (key, list) in [("skins", self.skins), ("animations", self.animations)] {
            if !list.is_empty() {
                json[key] = json!(list);
            }
        }
        Ok(container(serde_json::to_vec(&json).map_err(|e| e.to_string())?, self.bin))
    }
}

fn container(mut json: Vec<u8>, mut bin: Vec<u8>) -> Vec<u8> {
    json.resize(json.len().next_multiple_of(4), b' ');
    bin.resize(bin.len().next_multiple_of(4), 0);
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", json), (b"BIN\0", bin)] {
        out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(&chunk);
    }
    out
}
