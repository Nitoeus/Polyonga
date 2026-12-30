//! Surfaces, split by their materials.

use super::writer::{ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER, UNSIGNED_BYTE, UNSIGNED_INT, Writer};
use crate::model::Part;
use crate::triangles_by_swatch;
use glam::{Mat3, Mat4, Vec2, Vec3};
use polyonga_core::Document;
use polyonga_core::geometry::rig::Influences;
use polyonga_core::geometry::{Bounds, Mesh};
use serde_json::{Value, json};
use std::collections::HashMap;

/// A shape and where it goes in its mesh.
pub(super) struct Piece<'a> {
    pub part: &'a Part,
    pub place: Option<Mat4>,
}

/// The points of one material.
#[derive(Default)]
struct Points {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<Vec2>,
    has_uvs: bool,
    bones: Vec<Influences>,
    indices: Vec<u32>,
}

impl Writer {
    /// One mesh of several shapes. What has the same material is drawn at once.
    pub(super) fn mesh(&mut self, doc: &Document, name: &str, pieces: &[Piece]) -> Result<usize, String> {
        let mut all: Vec<(usize, Points)> = Vec::new();
        for piece in pieces {
            self.collect(doc, piece, &mut all)?;
        }
        let mut primitives = Vec::with_capacity(all.len());
        for (material, points) in all {
            let mut primitive = self.primitive(&points);
            primitive["material"] = json!(material);
            primitives.push(primitive);
        }
        self.meshes.push(json!({ "name": name, "primitives": primitives }));
        Ok(self.meshes.len() - 1)
    }

    /// Adds the triangles of a shape to those of their materials.
    fn collect(&mut self, doc: &Document, piece: &Piece, all: &mut Vec<(usize, Points)>) -> Result<(), String> {
        let Part { mesh: evaluated, cover, hold, .. } = piece.part;
        let repeat = cover.as_ref().map_or(1.0, |c| c.repeat);
        let normal_turn = piece.place.map(|p| Mat3::from_mat4(p).inverse().transpose());
        let is_mirrored = piece.place.is_some_and(|p| p.determinant() < 0.0);
        for (swatch, triangles) in triangles_by_swatch(evaluated).into_iter().filter(|t| !t.1.is_empty()) {
            let material = self.material(swatch, doc.palette.get(swatch), cover.as_ref())?;
            let known = all.iter().position(|(m, _)| *m == material).unwrap_or_else(|| {
                all.push((material, Points::default()));
                all.len() - 1
            });
            let points = &mut all[known].1;
            points.has_uvs |= evaluated.uvs.is_some();
            let mut shared: HashMap<(usize, u32, [u32; 3], [u32; 2]), u32> = HashMap::new();
            for (face, [a, b, c]) in triangles {
                // Vertices are shared inside a face, and between faces that look like one.
                let owner = if evaluated.normals.is_some() { usize::MAX } else { face };
                for v in if is_mirrored { [a, c, b] } else { [a, b, c] } {
                    let normal = evaluated.normal(face, v);
                    let uv = evaluated.uvs.as_ref().map_or(Vec2::ZERO, |u| u.at(&evaluated.mesh, face, v) * repeat);
                    let key = (owner, v, normal.to_array().map(f32::to_bits), uv.to_array().map(f32::to_bits));
                    points.indices.push(*shared.entry(key).or_insert_with(|| {
                        let position = evaluated.mesh.positions[v as usize];
                        points.positions.push(piece.place.map_or(position, |p| p.transform_point3(position)));
                        let normal = normal_turn.map_or(normal, |turn| (turn * normal).normalize_or_zero());
                        points.normals.push(if normal == Vec3::ZERO { Vec3::Y } else { normal });
                        points.uvs.push(uv);
                        points.bones.extend(hold.as_ref().map(|h| h.weights.0[v as usize]));
                        (points.positions.len() - 1) as u32
                    }));
                }
            }
        }
        Ok(())
    }

    /// A shape that nobody sees.
    pub(super) fn body(&mut self, name: &str, mesh: &Mesh) -> usize {
        let position = self.positions(&mesh.positions);
        let indices: Vec<u32> = mesh.faces.iter().flat_map(|f| f.verts.iter().copied()).collect();
        let indices = self.indices(&indices);
        let material = self.hidden_material();
        let primitive = json!({ "attributes": { "POSITION": position }, "indices": indices, "material": material });
        self.meshes.push(json!({ "name": name, "primitives": [primitive] }));
        self.meshes.len() - 1
    }

    fn positions(&mut self, points: &[Vec3]) -> usize {
        let bounds = Bounds::from_points(points.iter().copied());
        let index = self.vectors(points);
        self.accessors[index]["min"] = json!(bounds.min);
        self.accessors[index]["max"] = json!(bounds.max);
        index
    }

    fn indices(&mut self, indices: &[u32]) -> usize {
        let bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        self.accessor(&bytes, UNSIGNED_INT, "SCALAR", indices.len(), Some(ELEMENT_ARRAY_BUFFER))
    }

    fn primitive(&mut self, points: &Points) -> Value {
        let count = points.positions.len();
        let position = self.positions(&points.positions);
        let mut attributes = json!({ "POSITION": position, "NORMAL": self.vectors(&points.normals) });
        if points.has_uvs {
            let uvs: Vec<f32> = points.uvs.iter().flat_map(|v| v.to_array()).collect();
            attributes["TEXCOORD_0"] = json!(self.floats(&uvs, "VEC2", count, Some(ARRAY_BUFFER)));
        }
        if !points.bones.is_empty() {
            let bones: Vec<Influences> = points.bones.iter().map(tidy).collect();
            // A skeleton never has more than 256 bones.
            let joints: Vec<u8> = bones.iter().flatten().map(|b| b.0 as u8).collect();
            let shares: Vec<f32> = bones.iter().flatten().map(|b| b.1).collect();
            attributes["JOINTS_0"] = json!(self.accessor(&joints, UNSIGNED_BYTE, "VEC4", count, Some(ARRAY_BUFFER)));
            attributes["WEIGHTS_0"] = json!(self.floats(&shares, "VEC4", count, Some(ARRAY_BUFFER)));
        }
        json!({ "attributes": attributes, "indices": self.indices(&points.indices) })
    }
}

/// Names every bone once, leaves unused places at zero and makes the shares sum up to one.
/// Other programs refuse files without that.
fn tidy(shares: &Influences) -> Influences {
    let mut out = Influences::default();
    let mut count = 0;
    for &(bone, share) in shares.iter().filter(|s| s.1 > 0.0) {
        match out[..count].iter_mut().find(|o| o.0 == bone) {
            Some(known) => known.1 += share,
            None => {
                out[count] = (bone, share);
                count += 1;
            }
        }
    }
    let sum: f32 = out.iter().map(|o| o.1).sum();
    if sum > 0.0 {
        out.iter_mut().for_each(|o| o.1 /= sum);
    } else {
        out[0].1 = 1.0;
    }
    out
}
