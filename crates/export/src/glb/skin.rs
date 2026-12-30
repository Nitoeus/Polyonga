//! Models with a skeleton: bones as nodes, and surfaces that are tied to them.

use super::mesh::Piece;
use super::writer::Writer;
use super::{Source, placed};
use glam::{Mat4, Vec3};
use polyonga_core::{Object, Rig};
use serde_json::{Value, json};

/// The bones of a skeleton in the file.
pub(super) struct Joints<'a> {
    pub rig: &'a Rig,
    /// Node of the first bone. The others follow in their order.
    pub first: usize,
    /// Places of the bones from their parents.
    pub places: Vec<Vec3>,
    /// The model is mirrored, which files can only express in its points.
    pub is_mirrored: bool,
}

impl Writer {
    /// Writes an object with its skeleton at rest. Everything below it hangs on the bones,
    /// so groups are left out. `at` is the place of the object in its parent.
    pub(super) fn model(&mut self, source: &Source, root: &Object, at: Mat4) -> Result<Value, String> {
        let doc = &source.package.doc;
        let rig = root.rig.as_ref().ok_or("this object has no skeleton")?;
        let is_merged = source.package.options.merge;
        // The mesh keeps the name of the model, because engines show that one.
        let name = self.names.take(&if is_merged { format!("{}_rig", root.name) } else { root.name.clone() });
        let space = doc.rig_space(root.id);
        let is_mirrored = space.to_world.determinant() < 0.0;
        let flip = Mat4::from_scale(if is_mirrored { Vec3::new(-1.0, 1.0, 1.0) } else { Vec3::ONE });
        let to_rig = flip * space.to_world.inverse();

        let heads: Vec<Vec3> = rig.bones().iter().map(|b| flip.transform_point3(b.head * space.unit)).collect();
        let parent = |i: usize| rig.bones()[i].parent.and_then(|p| rig.index(p));
        let places = (0..heads.len()).map(|i| heads[i] - parent(i).map_or(Vec3::ZERO, |p| heads[p])).collect();
        let joints = Joints { rig, first: self.nodes.len(), places, is_mirrored };
        for (i, bone) in rig.bones().iter().enumerate() {
            // Files only know where bones begin. The rest is for reading them here again.
            let mut extras = json!({ "tail": flip.transform_vector3((bone.tail - bone.head) * space.unit) });
            if let Some(bend) = bone.bend {
                extras["bend"] = json!(flip.transform_vector3(bend));
            }
            let mut node = json!({ "name": bone.name, "translation": joints.places[i], "extras": extras });
            let children: Vec<usize> =
                (i + 1..heads.len()).filter(|&c| parent(c) == Some(i)).map(|c| joints.first + c).collect();
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            self.nodes.push(node);
        }
        let back: Vec<f32> = heads.iter().flat_map(|&h| Mat4::from_translation(-h).to_cols_array()).collect();
        let back = self.floats(&back, "MAT4", heads.len(), None);
        let numbers: Vec<usize> = (0..heads.len()).map(|i| joints.first + i).collect();
        self.skins.push(json!({ "name": name, "inverseBindMatrices": back, "joints": numbers }));
        let skin = self.skins.len() - 1;

        let is_top = |&i: &usize| parent(i).is_none();
        let mut children: Vec<usize> = (0..heads.len()).filter(is_top).map(|i| joints.first + i).collect();
        let parts = source.model.held_by(root.id);
        let pieces: Vec<Piece> = parts.iter().map(|p| Piece { place: Some(to_rig * p.world), part: p }).collect();
        for pieces in pieces.chunks(if is_merged { pieces.len() } else { 1 }) {
            let name = self.names.take(if is_merged { &root.name } else { &pieces[0].part.name });
            let mesh = self.mesh(doc, &name, pieces)?;
            children.push(self.push(json!({ "name": name, "mesh": mesh, "skin": skin })));
        }
        self.clips(&joints, &root.name);

        // The skeleton is in meters, whatever the size of the object is.
        let mut node = placed(at * Mat4::from_scale(space.unit.recip()) * flip);
        node["name"] = json!(name);
        node["children"] = json!(children);
        Ok(node)
    }
}
