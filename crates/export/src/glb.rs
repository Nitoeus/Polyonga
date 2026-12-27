//! Binary glTF 2.0. Groups become nodes and palette swatches become materials.

use crate::{Selection, evaluate, triangles_by_swatch};
use glam::Vec3;
use polyonga_core::geometry::Bounds;
use polyonga_core::{Document, Evaluated, Evaluator, Object, ObjectId, Swatch};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

#[derive(Default)]
struct Writer {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    materials: Vec<Value>,
    material_index: BTreeMap<u16, usize>,
    meshes: Vec<Value>,
    nodes: Vec<Value>,
}

pub fn encode(doc: &Document, selection: &Selection) -> Result<Vec<u8>, String> {
    let mut writer = Writer::default();
    let mut evaluator = Evaluator::default();
    let mut roots = Vec::new();
    for object in selection.roots(doc) {
        let index = writer.node(doc, selection, &mut evaluator, object.id)?;
        // A selected child keeps its place in the world.
        if object.parent.is_some() {
            let node = &mut writer.nodes[index];
            for key in ["translation", "rotation", "scale"] {
                node.as_object_mut().map(|n| n.remove(key));
            }
            node["matrix"] = json!(doc.world_matrix(object.id).to_cols_array());
        }
        roots.push(index);
    }
    let json = json!({
        "asset": { "version": "2.0", "generator": "polyonga" },
        "scene": 0,
        "scenes": [{ "name": doc.name, "nodes": roots }],
        "nodes": writer.nodes,
        "meshes": writer.meshes,
        "materials": writer.materials,
        "accessors": writer.accessors,
        "bufferViews": writer.views,
        "buffers": [{ "byteLength": writer.bin.len() }],
    });
    Ok(container(serde_json::to_vec(&json).map_err(|e| e.to_string())?, writer.bin))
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

impl Writer {
    fn node(
        &mut self,
        doc: &Document,
        selection: &Selection,
        evaluator: &mut Evaluator,
        id: ObjectId,
    ) -> Result<usize, String> {
        let object = doc.require(id)?.clone();
        let mut node = transform_node(&object);
        if !object.is_group() {
            let evaluated = evaluate(doc, evaluator, id)?;
            if !evaluated.mesh.faces.is_empty() {
                node["mesh"] = json!(self.mesh(doc, &object.name, &evaluated));
            }
        }
        let mut children = Vec::new();
        for child in doc.children(Some(id)).filter(|c| selection.contains(c.id)) {
            children.push(self.node(doc, selection, evaluator, child.id)?);
        }
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        self.nodes.push(node);
        Ok(self.nodes.len() - 1)
    }

    fn mesh(&mut self, doc: &Document, name: &str, evaluated: &Evaluated) -> usize {
        let mut primitives = Vec::new();
        for (swatch, triangles) in triangles_by_swatch(evaluated) {
            let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::<u32>::new());
            let mut shared: BTreeMap<(usize, u32), u32> = BTreeMap::new();
            for (face, triangle) in triangles {
                // Flat shading: vertices are shared inside a face but not between faces.
                let normal = evaluated.mesh.face_normal(face);
                for v in triangle {
                    indices.push(*shared.entry((face, v)).or_insert_with(|| {
                        positions.push(evaluated.mesh.positions[v as usize]);
                        normals.push(if normal == Vec3::ZERO { Vec3::Y } else { normal });
                        (positions.len() - 1) as u32
                    }));
                }
            }
            if indices.is_empty() {
                continue;
            }
            let bounds = Bounds::from_points(positions.iter().copied());
            let position = self.vectors(&positions);
            self.accessors[position]["min"] = json!(bounds.min);
            self.accessors[position]["max"] = json!(bounds.max);
            let normal = self.vectors(&normals);
            let index_bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            let index = self.accessor(&index_bytes, UNSIGNED_INT, "SCALAR", indices.len(), ELEMENT_ARRAY_BUFFER);
            primitives.push(json!({
                "attributes": { "POSITION": position, "NORMAL": normal },
                "indices": index,
                "material": self.material(swatch, doc.palette.get(swatch)),
            }));
        }
        self.meshes.push(json!({ "name": name, "primitives": primitives }));
        self.meshes.len() - 1
    }

    fn vectors(&mut self, values: &[Vec3]) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_array()).flat_map(f32::to_le_bytes).collect();
        self.accessor(&bytes, FLOAT, "VEC3", values.len(), ARRAY_BUFFER)
    }

    fn accessor(&mut self, bytes: &[u8], component: u32, kind: &str, count: usize, target: u32) -> usize {
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len(), "target": target,
        }));
        self.bin.extend_from_slice(bytes);
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": component, "count": count, "type": kind,
        }));
        self.accessors.len() - 1
    }

    fn material(&mut self, index: u16, swatch: &Swatch) -> usize {
        if let Some(&i) = self.material_index.get(&index) {
            return i;
        }
        let [r, g, b] = swatch.color.linear();
        let mut material = json!({
            "name": swatch.name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [r, g, b, 1.0],
                "metallicFactor": swatch.metallic,
                "roughnessFactor": swatch.roughness,
            },
        });
        if swatch.emissive > 0.0 {
            material["emissiveFactor"] = json!([r, g, b].map(|c| (c * swatch.emissive).min(1.0)));
        }
        self.materials.push(material);
        self.material_index.insert(index, self.materials.len() - 1);
        self.materials.len() - 1
    }
}

fn transform_node(object: &Object) -> Value {
    let t = &object.transform;
    json!({
        "name": object.name,
        "translation": t.position,
        "rotation": t.quat().normalize().to_array(),
        "scale": t.scale,
    })
}
