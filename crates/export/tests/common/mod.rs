//! A small reader that plays exported files like a game does.

#[allow(dead_code)]
pub mod builder;
#[allow(dead_code)]
pub mod fbx;
#[allow(dead_code)]
pub mod keys;
#[allow(dead_code)]
pub mod models;
#[allow(dead_code)]
pub mod reading;
#[allow(dead_code)]
pub mod records;

use glam::{Mat4, Quat, Vec3};
use serde_json::Value;

pub struct File {
    pub json: Value,
    bin: Vec<u8>,
}

impl File {
    pub fn new(glb: &[u8]) -> Self {
        let u32_at = |i: usize| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap()) as usize;
        let bin = 20 + u32_at(12);
        Self { json: serde_json::from_slice(&glb[20..bin]).unwrap(), bin: glb[bin + 8..].to_vec() }
    }

    pub fn list(&self, key: &str) -> &[Value] {
        self.json[key].as_array().map_or(&[], |a| a)
    }

    /// The numbers behind an accessor.
    pub fn numbers(&self, accessor: &Value) -> Vec<f32> {
        let accessor = &self.list("accessors")[index(accessor)];
        let view = &self.list("bufferViews")[index(&accessor["bufferView"])];
        let start = index(&view["byteOffset"]);
        let bytes = &self.bin[start..start + index(&view["byteLength"])];
        match index(&accessor["componentType"]) {
            5121 => bytes.iter().map(|&b| f32::from(b)).collect(),
            5125 => bytes.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as f32).collect(),
            _ => bytes.chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect(),
        }
    }

    pub fn vectors(&self, accessor: &Value) -> Vec<Vec3> {
        self.numbers(accessor).chunks(3).map(Vec3::from_slice).collect()
    }

    pub fn animation(&self, name: &str) -> &Value {
        self.list("animations").iter().find(|a| a["name"] == name).unwrap()
    }

    /// Places of all nodes in the world, at a moment of an animation.
    pub fn places(&self, moment: Option<(&str, f32)>) -> Vec<Mat4> {
        let nodes = self.list("nodes");
        let mut nodes_at: Vec<Value> = nodes.to_vec();
        if let Some((name, seconds)) = moment {
            let animation = self.animation(name);
            for channel in animation["channels"].as_array().unwrap() {
                let sampler = &animation["samplers"][index(&channel["sampler"])];
                let (times, values) = (self.numbers(&sampler["input"]), self.numbers(&sampler["output"]));
                assert!(times.is_sorted_by(|a, b| a < b), "{times:?}");
                let path = channel["target"]["path"].as_str().unwrap();
                if path == "weights" {
                    continue;
                }
                let to = times.partition_point(|&t| t <= seconds).clamp(1, times.len() - 1);
                let part = ((seconds - times[to - 1]) / (times[to] - times[to - 1])).clamp(0.0, 1.0);
                let value = if path == "rotation" {
                    let turn = |i: usize| Quat::from_slice(&values[i * 4..]);
                    turn(to - 1).slerp(turn(to), part).to_array().to_vec()
                } else {
                    let place = |i: usize| Vec3::from_slice(&values[i * 3..]);
                    place(to - 1).lerp(place(to), part).to_array().to_vec()
                };
                nodes_at[index(&channel["target"]["node"])][path] = value.into();
            }
        }
        let mut out = vec![Mat4::IDENTITY; nodes.len()];
        let mut open: Vec<(usize, Mat4)> =
            self.json["scenes"][0]["nodes"].as_array().unwrap().iter().map(|n| (index(n), Mat4::IDENTITY)).collect();
        while let Some((i, above)) = open.pop() {
            out[i] = above * local(&nodes_at[i]);
            open.extend(nodes[i]["children"].as_array().into_iter().flatten().map(|c| (index(c), out[i])));
        }
        out
    }

    /// Values of the shape keys of a node, at a moment of an animation.
    pub fn values(&self, node: usize, moment: Option<(&str, f32)>) -> Vec<f32> {
        let own = &self.list("nodes")[node];
        let usual = &self.list("meshes")[index(&own["mesh"])]["weights"];
        let mut out: Vec<f32> = usual.as_array().into_iter().flatten().map(|v| v.as_f64().unwrap() as f32).collect();
        let Some((name, seconds)) = moment else { return out };
        let animation = self.animation(name);
        for channel in animation["channels"].as_array().unwrap() {
            if channel["target"]["path"] != "weights" || index(&channel["target"]["node"]) != node {
                continue;
            }
            let sampler = &animation["samplers"][index(&channel["sampler"])];
            let (times, values) = (self.numbers(&sampler["input"]), self.numbers(&sampler["output"]));
            assert!(times.is_sorted_by(|a, b| a < b), "{times:?}");
            assert_eq!(values.len(), times.len() * out.len());
            let to = times.partition_point(|&t| t <= seconds).clamp(1, times.len() - 1);
            let part = ((seconds - times[to - 1]) / (times[to] - times[to - 1])).clamp(0.0, 1.0);
            let at = |i: usize, key: usize| values[i * out.len() + key];
            out = (0..out.len()).map(|k| at(to - 1, k) + (at(to, k) - at(to - 1, k)) * part).collect();
        }
        out
    }

    /// Triangles in the world with the normals of their first corners.
    pub fn triangles(&self, moment: Option<(&str, f32)>) -> Vec<([Vec3; 3], Vec3)> {
        let places = self.places(moment);
        let mut out = Vec::new();
        let nodes = self.list("nodes").iter().zip(&places).enumerate();
        for (number, (node, place)) in nodes.filter(|(_, (n, _))| n.get("mesh").is_some()) {
            let values = self.values(number, moment);
            for primitive in self.list("meshes")[index(&node["mesh"])]["primitives"].as_array().unwrap() {
                let attributes = &primitive["attributes"];
                let mut points = self.vectors(&attributes["POSITION"]);
                // Collision shapes have none.
                let mut normals = match attributes.get("NORMAL") {
                    Some(normals) => self.vectors(normals),
                    None => vec![Vec3::ZERO; points.len()],
                };
                for (target, value) in primitive["targets"].as_array().into_iter().flatten().zip(&values) {
                    let add = |to: &mut [Vec3], ways: Vec<Vec3>| {
                        assert_eq!(to.len(), ways.len());
                        to.iter_mut().zip(ways).for_each(|(p, w)| *p += w * *value);
                    };
                    add(&mut points, self.vectors(&target["POSITION"]));
                    add(&mut normals, self.vectors(&target["NORMAL"]));
                }
                // The place of the node does not count for shapes with bones.
                let moves: Vec<Mat4> = match node.get("skin") {
                    None => vec![*place; points.len()],
                    Some(skin) => {
                        let skin = &self.list("skins")[index(skin)];
                        let back = self.numbers(&skin["inverseBindMatrices"]);
                        let bones: Vec<Mat4> = (skin["joints"].as_array().unwrap().iter().zip(back.chunks(16)))
                            .map(|(joint, back)| places[index(joint)] * Mat4::from_cols_slice(back))
                            .collect();
                        let joints = self.numbers(&attributes["JOINTS_0"]);
                        let weights = self.numbers(&attributes["WEIGHTS_0"]);
                        let mix = |(joints, weights): (&[f32], &[f32])| {
                            assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
                            let one = |(j, w): (&f32, &f32)| bones[*j as usize] * *w;
                            joints.iter().zip(weights).map(one).fold(Mat4::ZERO, |a, b| a + b)
                        };
                        joints.chunks(4).zip(weights.chunks(4)).map(mix).collect()
                    }
                };
                let at = |i: f32| moves[i as usize].transform_point3(points[i as usize]);
                for corner in self.numbers(&primitive["indices"]).chunks(3) {
                    let normal = moves[corner[0] as usize].transform_vector3(normals[corner[0] as usize]);
                    let [a, b, c] = [at(corner[0]), at(corner[1]), at(corner[2])];
                    // Mirrored nodes turn their triangles around.
                    let is_mirrored = node.get("skin").is_none() && place.determinant() < 0.0;
                    out.push((if is_mirrored { [a, c, b] } else { [a, b, c] }, normal));
                }
            }
        }
        out
    }
}

pub fn index(value: &Value) -> usize {
    value.as_u64().unwrap() as usize
}

fn local(node: &Value) -> Mat4 {
    let numbers = |key: &str| -> Option<Vec<f32>> {
        Some(node.get(key)?.as_array()?.iter().map(|n| n.as_f64().unwrap() as f32).collect())
    };
    if let Some(matrix) = numbers("matrix") {
        return Mat4::from_cols_slice(&matrix);
    }
    Mat4::from_scale_rotation_translation(
        numbers("scale").map_or(Vec3::ONE, |s| Vec3::from_slice(&s)),
        numbers("rotation").map_or(Quat::IDENTITY, |r| Quat::from_slice(&r)),
        numbers("translation").map_or(Vec3::ZERO, |t| Vec3::from_slice(&t)),
    )
}
