//! Models with a skeleton: bones as nodes, and surfaces that are tied to them.

use super::morph::Forms;
use super::writer::Writer;
use super::{Source, placed};
use crate::model::Piece;
use crate::skeleton::Skeleton;
use glam::Mat4;
use polyonga_core::Object;
use serde_json::{Value, json};

/// The bones of a skeleton in the file.
pub(super) struct Joints<'a> {
    pub skeleton: Skeleton<'a>,
    /// Node of the first bone. The others follow in their order.
    pub first: usize,
}

impl Writer {
    /// Writes an object with its skeleton at rest. Everything below it hangs on the bones,
    /// so groups are left out. `at` is the place of the object in its parent.
    pub(super) fn model(&mut self, source: &Source, root: &Object, at: Mat4) -> Result<Value, String> {
        let doc = &source.package.doc;
        let joints = Joints { skeleton: Skeleton::new(doc, root)?, first: self.nodes.len() };
        let skeleton = &joints.skeleton;
        let is_merged = source.package.options.merge;
        // The mesh keeps the name of the model, because engines show that one.
        let name = self.names.take(&if is_merged { format!("{}_rig", root.name) } else { root.name.clone() });
        let bones = skeleton.rig.bones();
        for (i, bone) in bones.iter().enumerate() {
            // Files only know where bones begin. The rest is for reading them here again.
            let mut extras = json!({ "tail": skeleton.direction(bone.tail - bone.head, true) });
            if let Some(bend) = bone.bend {
                extras["bend"] = json!(skeleton.direction(bend, false));
            }
            let mut node = json!({ "name": bone.name, "translation": skeleton.step(i), "extras": extras });
            let children: Vec<usize> =
                (i + 1..bones.len()).filter(|&c| skeleton.parent(c) == Some(i)).map(|c| joints.first + c).collect();
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            self.nodes.push(node);
        }
        let back: Vec<f32> = skeleton.heads.iter().flat_map(|&h| Mat4::from_translation(-h).to_cols_array()).collect();
        let back = self.floats(&back, "MAT4", bones.len(), None);
        let numbers: Vec<usize> = (0..bones.len()).map(|i| joints.first + i).collect();
        self.skins.push(json!({ "name": name, "inverseBindMatrices": back, "joints": numbers }));
        let skin = self.skins.len() - 1;

        let is_top = |&i: &usize| skeleton.parent(i).is_none();
        let mut children: Vec<usize> = (0..bones.len()).filter(is_top).map(|i| joints.first + i).collect();
        let parts = source.model.held_by(root.id);
        let pieces: Vec<Piece> =
            parts.iter().map(|p| Piece { place: Some(skeleton.to_bones() * p.world), part: p }).collect();
        let mut shapes = Vec::new();
        for pieces in pieces.chunks(if is_merged { pieces.len() } else { 1 }) {
            let name = self.names.take(if is_merged { &root.name } else { &pieces[0].part.name });
            let mesh = self.mesh(doc, &name, pieces)?;
            let node = self.push(json!({ "name": name, "mesh": mesh, "skin": skin }));
            shapes.push((node, Forms::of(pieces)));
            children.push(node);
        }
        self.clips(&joints, &shapes, &root.name);

        let mut node = placed(skeleton.place(at));
        node["name"] = json!(name);
        node["children"] = json!(children);
        Ok(node)
    }
}
