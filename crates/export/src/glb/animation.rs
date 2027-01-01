//! Clips. Files only know straight ways between keys, so the curves are measured at every
//! frame, and keys that change nothing are left out again.

use super::morph::Forms;
use super::skin::Joints;
use super::writer::Writer;
use crate::curve::{needed, shift_error, turn_error, value_error};
use crate::skeleton::{moved_bones, shifted_bones};
use serde_json::json;
use std::collections::HashMap;

impl Writer {
    /// `shapes` are the nodes of the surfaces with their shape keys.
    pub(super) fn clips(&mut self, joints: &Joints, shapes: &[(usize, Forms)], model: &str) {
        let skeleton = &joints.skeleton;
        let (moved, shifted) = (moved_bones(skeleton.rig), shifted_bones(skeleton.rig));
        // Like bones, every clip sets all shape keys that any of them moves.
        let formed: Vec<&(usize, Forms)> = shapes.iter().filter(|(_, f)| f.is_moved(skeleton.rig)).collect();
        if moved.is_empty() && formed.is_empty() {
            return;
        }
        for clip in skeleton.rig.clips() {
            let (mut channels, mut samplers) = (Vec::new(), Vec::new());
            let mut times = HashMap::new();
            let mut add = |writer: &mut Self, node: usize, path: &str, frames: Vec<f32>, values: Vec<f32>| {
                let key: Vec<u32> = frames.iter().map(|f| f.to_bits()).collect();
                let input = *times.entry(key).or_insert_with(|| writer.times(&frames, clip.rate));
                let (kind, size) = match path {
                    "rotation" => ("VEC4", 4),
                    "translation" => ("VEC3", 3),
                    _ => ("SCALAR", 1),
                };
                let output = writer.floats(&values, kind, values.len() / size, None);
                channels.push(json!({ "sampler": samplers.len(), "target": { "node": node, "path": path } }));
                samplers.push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
            };
            for (i, bone) in skeleton.rig.bones().iter().enumerate().filter(|(_, b)| moved.contains(&b.id)) {
                let (turns, shifts) = skeleton.measure(clip, bone.id);
                let kept = needed(&turns, turn_error);
                let values = kept.iter().flat_map(|&k| turns[k].1.to_array()).collect();
                add(self, joints.first + i, "rotation", kept.iter().map(|&k| turns[k].0).collect(), values);
                if shifted.contains(&bone.id) {
                    let kept = needed(&shifts, shift_error);
                    let values = kept.iter().flat_map(|&k| (skeleton.step(i) + shifts[k].1).to_array()).collect();
                    add(self, joints.first + i, "translation", kept.iter().map(|&k| shifts[k].0).collect(), values);
                }
            }
            for (node, forms) in &formed {
                let curve = forms.measure(skeleton.rig, clip);
                let curve: Vec<(f32, &[f32])> = curve.iter().map(|(frame, values)| (*frame, &values[..])).collect();
                let kept = needed(&curve, value_error);
                let values = kept.iter().flat_map(|&k| curve[k].1).copied().collect();
                add(self, *node, "weights", kept.iter().map(|&k| curve[k].0).collect(), values);
            }
            let name = self.names.take_clip(clip, model);
            // Files have no other place for it. Only few programs look there.
            let extras = json!({ "loop": clip.loops });
            self.animations.push(json!({ "name": name, "channels": channels, "samplers": samplers, "extras": extras }));
        }
    }

    fn times(&mut self, frames: &[f32], rate: u32) -> usize {
        let seconds: Vec<f32> = frames.iter().map(|f| f / rate as f32).collect();
        let index = self.floats(&seconds, "SCALAR", seconds.len(), None);
        self.accessors[index]["min"] = json!([seconds[0]]);
        self.accessors[index]["max"] = json!([seconds[seconds.len() - 1]]);
        index
    }
}
