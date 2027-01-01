//! What the Skeleton workspace works on.

use crate::editor::Editor;
use crate::i18n::I18n;
use glam::{EulerRot, Quat, Vec3};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::{BoneId, ObjectId, Rig, Session};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RigMode {
    /// Placing the bones inside of the model, which is shown at rest.
    #[default]
    Joints,
    Pose,
    /// Painting how much the bones move the model.
    Weights,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TemplateKind {
    #[default]
    Person,
    Animal,
    Chain,
}

pub struct Rigging {
    pub kind: TemplateKind,
    /// Bones of a new chain.
    pub count: u32,
    pub mode: RigMode,
    pub bone: Option<BoneId>,
    /// Changes to bones are repeated on the other side.
    pub is_symmetric: bool,
    /// The same for poses.
    pub mirrors_pose: bool,
    /// Name for the next saved pose, and the saved one that was used last.
    pub pose_name: String,
    pub pose: Option<String>,
    /// Typed angles, because other angles can mean the same rotation.
    angles: Option<(BoneId, Quat, Vec3)>,
}

impl Default for Rigging {
    fn default() -> Self {
        Self {
            kind: TemplateKind::default(),
            count: 4,
            mode: RigMode::default(),
            bone: None,
            is_symmetric: true,
            mirrors_pose: false,
            pose_name: String::new(),
            pose: None,
            angles: None,
        }
    }
}

impl Rigging {
    pub fn template(&self) -> Template {
        match self.kind {
            TemplateKind::Person => Template::Person,
            TemplateKind::Animal => Template::Animal,
            TemplateKind::Chain => Template::Chain(self.count as usize),
        }
    }

    pub fn leave_bone(&mut self) {
        (self.bone, self.angles) = (None, None);
    }

    pub fn use_pose(&mut self, name: &str) {
        name.clone_into(&mut self.pose_name);
        self.pose = Some(name.to_owned());
    }

    /// Degrees around the three axes, as in the fields of objects.
    pub fn angles(&self, bone: BoneId, turn: Quat) -> Vec3 {
        if let Some((id, known, angles)) = self.angles
            && (id, known) == (bone, turn)
        {
            return angles;
        }
        let (y, x, z) = turn.to_euler(EulerRot::YXZ);
        // Adding zero turns -0 into 0.
        Vec3::new(x, y, z).map(|a| (a.to_degrees() * 10.0).round() / 10.0 + 0.0)
    }

    pub fn keep_angles(&mut self, bone: BoneId, turn: Quat, angles: Vec3) {
        self.angles = Some((bone, turn, angles));
    }
}

pub fn turn_of(angles: Vec3) -> Quat {
    let [x, y, z] = angles.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

/// Known names of bones in the language of the window. Others stay as they are.
pub fn bone_name(i18n: I18n, name: &str) -> String {
    let sides = [("left_", "rig.left"), ("right_", "rig.right")];
    let side = sides.into_iter().find_map(|(start, key)| Some((i18n.t(key), name.strip_prefix(start)?)));
    let (side, rest) = side.map_or(("", name), |(side, rest)| (side, rest));
    let (part, number) = match rest.rsplit_once('_') {
        Some((part, n)) if n.parse::<u32>().is_ok() => (part, n),
        _ => (rest, ""),
    };
    match i18n.find(&format!("bone.{part}")) {
        Some(part) => [side, part, number].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "),
        None => name.to_owned(),
    }
}

/// Name of what a track of a clip moves: a bone or a shape key.
pub fn track_name(i18n: I18n, rig: &Rig, id: BoneId) -> String {
    let shape = || rig.shape(id).map(|s| s.name.clone());
    rig.get(id).map(|b| bone_name(i18n, &b.name)).or_else(shape).unwrap_or_default()
}

impl Editor {
    /// Skeleton of the selected model, or the only one there is.
    pub fn rig_target(&self, session: &Session) -> Option<(ObjectId, Arc<Rig>)> {
        let doc = session.doc();
        if let Some(&first) = session.selection.first() {
            return doc.rig_of(first).map(|(root, rig)| (root, rig.clone()));
        }
        let mut all = doc.objects().iter().filter_map(|o| Some((o.id, o.rig.clone()?)));
        all.next().filter(|_| all.next().is_none())
    }

    /// Skeleton and bone that commands change.
    pub fn target_bone(&self, session: &Session) -> Option<(ObjectId, BoneId)> {
        Some((self.rig_target(session)?.0, self.rigging.bone?))
    }

    /// Selected part of a model, apart from the object that holds the skeleton.
    pub fn rig_part(&self, session: &Session) -> Option<ObjectId> {
        let [id] = session.selection[..] else { return None };
        let is_shape = session.doc().get(id).is_some_and(|o| !o.is_group());
        let (root, _) = session.doc().rig_of(id)?;
        (root != id || is_shape).then_some(id)
    }

    /// Objects that get a new skeleton: the selection, or the model when there is only one.
    pub fn riggable(&self, session: &Session) -> Vec<ObjectId> {
        if !session.selection.is_empty() {
            return session.selection.clone();
        }
        let all: Vec<_> = session.doc().children(None).filter(|o| o.visible).map(|o| o.id).collect();
        if all.len() == 1 { all } else { Vec::new() }
    }

    pub(crate) fn sync_bone(&mut self, session: &Session) {
        let Some(bone) = self.rigging.bone else { return };
        if !self.rig_target(session).is_some_and(|(_, rig)| rig.get(bone).is_some()) {
            self.rigging.leave_bone();
        }
    }
}
