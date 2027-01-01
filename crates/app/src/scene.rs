//! What the 3D view shows of the project.

use crate::alone::Hidden;
use crate::editor::Editor;
use crate::rigging::RigMode;
use glam::Vec3;
use polyonga_core::geometry::Bounds;
use polyonga_core::{Evaluated, Instance, ObjectId, Rig, Session, Stance};
use std::sync::Arc;

/// What the scene depends on.
pub(crate) struct SceneState {
    revision: u64,
    /// Skeletons whose models are shown without a pose.
    resting: Vec<ObjectId>,
    /// Objects that are shown without their shape keys, because their points are changed.
    bare: Vec<ObjectId>,
    /// Skeleton in the pose of a clip.
    animated: Option<(ObjectId, Arc<Rig>)>,
    alone: Option<Hidden>,
}

/// The selected part of the scene, which many things ask for in every picture.
pub(crate) struct Selected {
    scene: u64,
    selection: Vec<ObjectId>,
    instances: Arc<[Instance]>,
    bounds: Bounds,
}

impl PartialEq for SceneState {
    fn eq(&self, other: &Self) -> bool {
        let is_same_pose = match (&self.animated, &other.animated) {
            (Some((id, a)), Some((other, b))) => id == other && Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let is_same_part = match (&self.alone, &other.alone) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let is_same_form = self.resting == other.resting && self.bare == other.bare;
        is_same_pose && is_same_part && is_same_form && self.revision == other.revision
    }
}

impl SceneState {
    fn stance(&self, root: ObjectId) -> Stance {
        match &self.animated {
            _ if self.resting.contains(&root) => Stance::Rest,
            Some((id, rig)) if *id == root => Stance::As(rig.clone()),
            _ => Stance::Own,
        }
    }
}

impl Editor {
    /// Visible shapes, evaluated again only after something changed.
    pub fn scene(&mut self, session: &Session) -> &[Instance] {
        let animated = self.keep_shown_rig(session);
        let state = SceneState {
            revision: session.revision(),
            resting: self.resting_rigs(session),
            bare: self.edited_objects(session),
            animated,
            alone: self.alone.clone(),
        };
        if self.scene_state.as_ref() != Some(&state) {
            // Old poses can only be used again when nobody holds them.
            self.selected = None;
            self.scene =
                self.evaluator.scene_of(session.doc(), |root| state.stance(root), |id| state.bare.contains(&id));
            if let Some(hidden) = &self.alone {
                self.scene.retain(|i| !hidden.contains(&i.id));
            }
            self.scene_state = Some(state);
            self.scene_count += 1;
            self.tell_carried();
        }
        &self.scene
    }

    /// Changes whenever [`Self::scene`] does.
    pub fn scene_count(&mut self, session: &Session) -> u64 {
        self.scene(session);
        self.scene_count
    }

    /// Objects whose points, surface or shape key is changed right now.
    fn edited_objects(&self, session: &Session) -> Vec<ObjectId> {
        let edited = [
            self.mesh_edit.as_ref().map(|e| e.id),
            self.sculpt.as_ref().map(|s| s.id),
            self.painting.as_ref().map(|p| p.id),
            crate::morphing::edited(session),
        ];
        edited.into_iter().flatten().collect()
    }

    /// Skeletons whose model is shown without its pose, because something is changed there
    /// that belongs to the rest.
    fn resting_rigs(&self, session: &Session) -> Vec<ObjectId> {
        let doc = session.doc();
        let holder = |id: ObjectId| doc.rig_of(id).map(|r| r.0);
        let mut out: Vec<ObjectId> = self.edited_objects(session).into_iter().filter_map(holder).collect();
        if !self.workspace.has_bones() {
            // Arrows and numbers of a part would not fit to a place that its bones moved it to.
            let inside = |&id: &ObjectId| holder(id).filter(|&root| root != id);
            out.extend(session.selection.iter().filter_map(inside));
        } else if self.rig_mode() == RigMode::Joints {
            out.extend(self.rig_target(session).map(|(root, _)| root));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Says once that paint had to move because its shape got other faces.
    fn tell_carried(&mut self) {
        let is_carried = |i: &&Instance| i.cover.as_ref().is_some_and(|c| c.is_carried);
        let carried: Vec<_> = self.scene.iter().filter(is_carried).map(|i| i.id).collect();
        if carried.iter().any(|id| !self.carried.contains(id)) {
            let text = self.i18n().t("painting.carried");
            self.toasts.info(text);
        }
        self.carried = carried;
    }

    /// Real size of an object in meters.
    pub fn size(&mut self, session: &Session, id: ObjectId) -> Vec3 {
        let revision = session.revision();
        match self.size {
            Some((known, of, size)) if (known, of) == (revision, id) => size,
            _ => {
                let size = self.evaluator.size(session.doc(), id);
                self.size = Some((revision, id, size));
                size
            }
        }
    }

    pub fn instance(&mut self, session: &Session, id: ObjectId) -> Option<Instance> {
        self.scene(session).iter().find(|i| i.id == id).cloned()
    }

    /// The mesh whose points, edges and faces are edited.
    pub fn cage(&mut self, session: &Session) -> Option<Instance> {
        let edit = self.mesh_edit.as_ref()?;
        let (id, world) = (edit.id, edit.world(session.doc()));
        let object = session.doc().get(id)?;
        if object.modifiers.is_empty() {
            return self.instance(session, id);
        }
        if self.cage.as_ref().is_none_or(|(known, _)| !Arc::ptr_eq(known, object)) {
            self.cage = Some((object.clone(), Arc::new(Evaluated::base(object))));
        }
        let mesh = self.cage.as_ref()?.1.clone();
        Some(Instance { id, world, mesh, cover: None, is_operand: false })
    }

    /// Instances of the selected objects and everything below them. Boolean operands
    /// only count when they are selected themselves.
    pub fn selected_instances(&mut self, session: &Session) -> Arc<[Instance]> {
        self.selected(session).instances.clone()
    }

    pub fn selection_bounds(&mut self, session: &Session) -> Bounds {
        self.selected(session).bounds
    }

    fn selected(&mut self, session: &Session) -> &Selected {
        let scene = self.scene_count(session);
        let selection = &session.selection;
        let known = self.selected.take().filter(|s| s.scene == scene && s.selection == *selection);
        self.selected.insert(known.unwrap_or_else(|| {
            let ids = session.doc().subtrees(selection);
            let wanted = |i: &&Instance| ids.contains(&i.id) && (!i.is_operand || selection.contains(&i.id));
            let instances: Arc<[Instance]> = self.scene.iter().filter(wanted).cloned().collect();
            let bounds = instances.iter().fold(Bounds::EMPTY, |b, i| b.union(i.bounds()));
            Selected { scene, selection: selection.clone(), instances, bounds }
        }))
    }

    pub fn model_bounds(&mut self, session: &Session) -> Bounds {
        self.scene(session).iter().filter(|i| !i.is_operand).fold(Bounds::EMPTY, |b, i| b.union(i.bounds()))
    }
}
