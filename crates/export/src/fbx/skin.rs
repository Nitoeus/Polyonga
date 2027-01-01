//! Models with a skeleton: bones as objects, and surfaces that are tied to them.

use super::node::Node;
use super::place::{Place, numbers};
use super::{Scene, Source, Spot};
use crate::model::Piece;
use crate::skeleton::Skeleton;
use glam::{Mat4, Quat, Vec3};
use polyonga_core::Object;
use polyonga_core::geometry::rig::Influences;

impl Scene {
    /// Writes an object with its skeleton at rest. Everything below it hangs on the bones,
    /// so groups are left out. `at` is the place of the object in its parent.
    pub(super) fn rigged(&mut self, source: &Source, root: &Object, parent: Spot, at: Mat4) -> Result<(), String> {
        let skeleton = Skeleton::new(&source.package.doc, root)?;
        let is_merged = source.package.options.merge;
        // The mesh keeps the name of the model, because engines show that one.
        let name = self.names.take(&if is_merged { format!("{}_rig", root.name) } else { root.name.clone() });
        let top = self.placed("Null", &name, parent, skeleton.place(at));
        let mut bones: Vec<Spot> = Vec::new();
        for (i, bone) in skeleton.rig.bones().iter().enumerate() {
            // Parents come first.
            let parent = skeleton.parent(i).map_or(top, |p| bones[p]);
            let place = Place::new(skeleton.step(i), Quat::IDENTITY, Vec3::ONE);
            bones.push(self.model("LimbNode", &bone.name, parent, place));
        }
        let mut rest = vec![top];
        rest.extend(&bones);
        let parts = source.model.held_by(root.id);
        let place = |world: Mat4| Some(skeleton.to_bones() * world);
        let mut channels = Vec::new();
        let pieces: Vec<Piece> = parts.iter().map(|p| Piece { place: place(p.world), part: p }).collect();
        for pieces in pieces.chunks(if is_merged { pieces.len() } else { 1 }) {
            let name = self.names.take(if is_merged { &root.name } else { &pieces[0].part.name });
            let spot = self.placed("Mesh", &name, top, Mat4::IDENTITY);
            let mesh = self.mesh(&source.package.doc, &name, spot, pieces)?;
            self.skin(&name, mesh.id, spot, &bones, &mesh.bones);
            channels.extend(mesh.channels);
            rest.push(spot);
        }
        self.rest(&name, &rest);
        self.clips(&skeleton, &bones, &channels, &root.name);
        Ok(())
    }

    /// Ties the points of a mesh to the bones.
    fn skin(&mut self, name: &str, mesh: i64, spot: Spot, bones: &[Spot], shares: &[Influences]) {
        let mut held: Vec<(Vec<i32>, Vec<f64>)> = vec![Default::default(); bones.len()];
        for (point, shares) in shares.iter().enumerate() {
            for &(bone, share) in shares.iter().filter(|s| s.1 > 0.0) {
                let (points, all) = &mut held[usize::from(bone)];
                points.push(point as i32);
                all.push(f64::from(share));
            }
        }
        let skin = self.add(|id| {
            Node::object("Deformer", id, name, "Deformer", "Skin")
                .with([Node::of("Version", 101), Node::of("Link_DeformAcuracy", 50.0)])
        });
        self.link(skin, mesh);
        for (bone, (points, shares)) in bones.iter().zip(held).filter(|(_, (points, _))| !points.is_empty()) {
            let cluster = self.add(|id| {
                Node::object("Deformer", id, name, "SubDeformer", "Cluster").with([
                    Node::of("Version", 100),
                    Node::of("UserData", "").value(""),
                    Node::of("Indexes", points),
                    Node::of("Weights", shares),
                    // Leads from the mesh to the bone, although its name sounds different.
                    Node::of("Transform", numbers(bone.world.inverse() * spot.world)),
                    Node::of("TransformLink", numbers(bone.world)),
                ])
            });
            self.link(cluster, skin);
            self.link(bone.id, cluster);
        }
    }

    /// Notes where everything is while no clip plays.
    fn rest(&mut self, name: &str, spots: &[Spot]) {
        let places = spots.iter().map(|spot| {
            Node::new("PoseNode").with([Node::of("Node", spot.id), Node::of("Matrix", numbers(spot.world))])
        });
        self.add(|id| {
            Node::object("Pose", id, name, "Pose", "BindPose")
                .with([
                    Node::of("Type", "BindPose"),
                    Node::of("Version", 100),
                    Node::of("NbPoseNodes", spots.len() as i32),
                ])
                .with(places)
        });
    }
}
