//! Skeletons as a part of the project.

use super::{BoneId, Result, Rig};
use crate::document::Document;
use crate::eval::Evaluator;
use crate::object::{Object, ObjectId};
use glam::{Mat4, Vec3};
use polyonga_geometry::Mesh;
use polyonga_geometry::rig::fit::Template;
use std::collections::HashMap;
use std::sync::Arc;

/// Leads from a skeleton in meters to the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigSpace {
    /// Length of the axes of the object in meters.
    pub unit: Vec3,
    pub to_world: Mat4,
}

impl RigSpace {
    /// A place of the world as the skeleton sees it, in meters.
    pub fn from_world(&self, point: Vec3) -> Vec3 {
        self.to_world.inverse().transform_point3(point)
    }
}

impl Document {
    /// The skeleton that moves an object, and the object that holds it.
    pub fn rig_of(&self, id: ObjectId) -> Option<(ObjectId, &Arc<Rig>)> {
        let mut at = self.get(id);
        while let Some(object) = at {
            if let Some(rig) = &object.rig {
                return Some((object.id, rig));
            }
            at = object.parent.and_then(|p| self.get(p));
        }
        None
    }

    pub fn rig_space(&self, root: ObjectId) -> RigSpace {
        let unit = self.unit_lengths(root).max(Vec3::splat(1e-6));
        RigSpace { unit, to_world: self.world_matrix(root) * Mat4::from_scale(unit.recip()) }
    }

    /// Puts a skeleton into objects, which become one group when there are several.
    /// Returns the object that holds the skeleton. An old skeleton is replaced.
    pub fn add_rig(
        &mut self,
        ids: &[ObjectId],
        template: Template,
        name: &str,
        evaluator: &mut Evaluator,
    ) -> Result<ObjectId> {
        let top = self.top_level(ids);
        let root = match top[..] {
            [] => return Err("there is no visible shape for a skeleton".into()),
            [id] => self.rig_of(id).map_or(id, |(root, _)| root),
            _ => {
                if top.iter().any(|&id| self.rig_of(id).is_some()) {
                    return Err("a part of it already has a skeleton".into());
                }
                let bounds = evaluator.bounds(self, &top);
                if bounds.is_empty() {
                    return Err("there is no visible shape for a skeleton".into());
                }
                self.group(&top, name, bounds.center().with_y(bounds.min.y))?
            }
        };
        let below = self.subtree(root);
        if below[1..].iter().any(|&id| self.get(id).is_some_and(|o| o.rig.is_some())) {
            return Err("a part of it already has a skeleton".into());
        }
        let space = self.rig_space(root);
        let to_rig = space.to_world.inverse();
        let mut mesh = Mesh::default();
        for part in evaluator.rest_scene(self).iter().filter(|i| !i.is_operand && below.contains(&i.id)) {
            let mut one = part.mesh.mesh.clone();
            one.sharp.clear();
            one.transform(to_rig * part.world);
            mesh.append(&one);
        }
        let mut rig = Rig::fitted(template.fit(&mesh)?, space.unit);
        if let Some(old) = &self.require(root)?.rig {
            rig.take_poses(old);
            rig.take_clips(old);
        }
        rig.validate()?;
        self.forget_bones(root)?;
        self.get_mut(root)?.rig = Some(Arc::new(rig));
        Ok(root)
    }

    /// Lets every part choose its bones again.
    fn forget_bones(&mut self, root: ObjectId) -> Result {
        for id in self.subtree(root) {
            let object = self.require(id)?;
            if object.follows.is_some() || object.weights.is_some() {
                let object = self.get_mut(id)?;
                (object.follows, object.weights) = (None, None);
            }
        }
        Ok(())
    }

    pub fn remove_rig(&mut self, root: ObjectId) -> Result {
        if self.get_mut(root)?.rig.take().is_none() {
            return Err("this object has no skeleton".into());
        }
        self.forget_bones(root)
    }

    pub fn edit_rig<T>(&mut self, root: ObjectId, change: impl FnOnce(&mut Rig) -> Result<T>) -> Result<T> {
        let rig = self.get_mut(root)?.rig.as_mut().ok_or("this object has no skeleton")?;
        let before = rig.clone();
        let rig = Arc::make_mut(rig);
        let out = change(rig)?;
        rig.clean_poses();
        rig.clean_clips();
        rig.validate()?;
        let rig = rig.clone();
        self.replace_bones(root, &before, &rig)?;
        Ok(out)
    }

    /// Gives what removed bones moved to the ones above them.
    fn replace_bones(&mut self, root: ObjectId, old: &Rig, new: &Rig) -> Result {
        let mut heirs: HashMap<BoneId, BoneId> = HashMap::new();
        for bone in old.bones().iter().filter(|b| new.get(b.id).is_none()) {
            // Parents come first, so theirs is known already.
            let above = bone.parent.map(|p| heirs.get(&p).copied().unwrap_or(p));
            heirs.insert(bone.id, above.filter(|&p| new.get(p).is_some()).unwrap_or(new.bones()[0].id));
        }
        if heirs.is_empty() {
            return Ok(());
        }
        for id in self.subtree(root) {
            let object = self.require(id)?;
            if object.follows.is_some_and(|b| heirs.contains_key(&b)) {
                self.get_mut(id)?.follows = None;
            } else if let Some(weights) = object.weights.as_ref().and_then(|w| w.without(&heirs)) {
                self.get_mut(id)?.weights = Some(Arc::new(weights));
            }
        }
        Ok(())
    }

    /// Ties shapes to a single bone, or lets them find their bones on their own again.
    /// Painted weights are gone then.
    pub fn follow(&mut self, ids: &[ObjectId], bone: Option<BoneId>) -> Result {
        for &id in ids {
            let (_, rig) = self.rig_of(id).ok_or("this object has no skeleton")?;
            if let Some(bone) = bone {
                rig.require(bone)?;
            }
            for part in self.subtree(id) {
                let object = self.get_mut(part)?;
                (object.follows, object.weights) = (bone, None);
            }
        }
        Ok(())
    }

    /// Lets everything below an object find its bones on its own where it was painted.
    pub fn forget_weights(&mut self, id: ObjectId) -> Result {
        for part in self.subtree(id) {
            if self.require(part)?.weights.is_some() {
                self.get_mut(part)?.weights = None;
            }
        }
        Ok(())
    }

    /// Called after objects moved to another place in the tree.
    pub(crate) fn leave_rig(&mut self, id: ObjectId, before: Option<ObjectId>) -> Result {
        if self.rig_of(id).map(|r| r.0) == before { Ok(()) } else { self.forget_bones(id) }
    }

    pub(crate) fn validate_rigs(&self) -> Result {
        let rigs = self.objects.iter().filter_map(|o: &Arc<Object>| Some((o, o.rig.as_ref()?)));
        rigs.into_iter().try_for_each(|(o, rig)| rig.validate().map_err(|e| format!("object '{}': {e}", o.name)))
    }
}
