//! Commands for skeletons.

use crate::editor::Editor;
use crate::rigging::RigMode;
use crate::workspace::Workspace;
use polyonga_core::geometry::rig::WeightTool;
use polyonga_core::{Rig, Session};

type Result = std::result::Result<(), String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RigAction {
    /// Puts the chosen template into the selection.
    Create,
    Remove,
    Mode(RigMode),
    AddBone,
    DeleteBone,
    /// Repeats the side of the selected bone on the other one.
    MirrorSide,
    ResetBone,
    ResetPose,
    /// Ties the selected part to the selected bone, or frees it.
    Follow(bool),
    /// Lets the left side do what the right one did, and the other way round.
    MirrorPose,
    /// Remembers the pose under the typed name, or a new one.
    SavePose,
    /// Place in the list, and whether the sides are swapped.
    ApplyPose(usize, bool),
    /// Gives the last used pose the typed name.
    RenamePose,
    DeletePose(usize),
    Brush(WeightTool),
    /// Weights that are found automatically again.
    ResetWeights,
}

pub(super) fn run(ed: &mut Editor, session: &mut Session, action: RigAction) -> Result {
    if action == RigAction::Create {
        return create(ed, session);
    }
    let (root, rig) = ed.rig_target(session).ok_or("select a model with a skeleton first")?;
    let bone = ed.rigging.bone.ok_or_else(|| "select a bone first".to_owned());
    let is_symmetric = ed.rigging.is_symmetric;
    match action {
        RigAction::Create => {}
        RigAction::Remove => {
            session.edit(|doc| doc.remove_rig(root))?;
            session.selection = vec![root];
        }
        RigAction::Mode(mode) => {
            ed.enter(Workspace::Rig);
            ed.rigging.mode = mode;
        }
        RigAction::AddBone => {
            let bone = bone?;
            let added = session.edit(|doc| doc.edit_rig(root, |rig| rig.add_bone(bone, is_symmetric)))?;
            ed.enter(Workspace::Rig);
            (ed.rigging.mode, ed.rigging.bone) = (RigMode::Joints, Some(added));
        }
        RigAction::DeleteBone => {
            let bone = bone?;
            let parent = session.edit(|doc| {
                doc.edit_rig(root, |rig| {
                    let parent = rig.get(bone).and_then(|b| b.parent);
                    rig.remove_bone(bone, is_symmetric).map(|()| parent)
                })
            })?;
            ed.rigging.bone = parent;
        }
        RigAction::MirrorSide => {
            let bone = bone?;
            session.edit(|doc| doc.edit_rig(root, |rig| rig.mirror_side(bone)))?;
        }
        RigAction::ResetBone | RigAction::ResetPose => {
            let only = if action == RigAction::ResetBone { Some(bone?) } else { None };
            ed.change_pose(session, false, |rig| {
                rig.reset_pose(only);
                Ok(())
            })?;
        }
        RigAction::MirrorPose => ed.change_pose(session, false, |rig| {
            rig.mirror_pose();
            Ok(())
        })?,
        RigAction::SavePose => {
            let typed = ed.rigging.pose_name.trim();
            let name = if typed.is_empty() { free_name(&rig, ed.i18n().t("rig.pose")) } else { typed.to_owned() };
            let shown = ed.shown_rig(session).map_or(rig, |(_, shown)| shown);
            session.edit(|doc| doc.edit_rig(root, |rig| rig.save_pose_of(&name, &shown)))?;
            ed.rigging.use_pose(&name);
        }
        RigAction::ApplyPose(i, is_mirrored) => {
            let name = pose_at(&rig, i)?;
            ed.change_pose(session, true, |rig| rig.apply_pose(&name, is_mirrored))?;
            ed.rigging.use_pose(&name);
        }
        RigAction::RenamePose => {
            let (old, new) = (ed.rigging.pose.clone().ok_or(NO_POSE)?, ed.rigging.pose_name.trim().to_owned());
            session.edit(|doc| doc.edit_rig(root, |rig| rig.rename_pose(&old, &new)))?;
            ed.rigging.use_pose(&new);
        }
        RigAction::DeletePose(i) => {
            let name = pose_at(&rig, i)?;
            session.edit(|doc| doc.edit_rig(root, |rig| rig.delete_pose(&name)))?;
            if ed.rigging.pose == Some(name) {
                (ed.rigging.pose, ed.rigging.pose_name) = (None, String::new());
            }
        }
        RigAction::Brush(tool) => {
            ed.enter(Workspace::Rig);
            (ed.rigging.mode, ed.weighting.tool) = (RigMode::Weights, tool);
        }
        RigAction::ResetWeights => session.edit(|doc| doc.forget_weights(root))?,
        RigAction::Follow(is_tied) => {
            let part = ed.rig_part(session).ok_or("select one shape first")?;
            let bone = if is_tied { Some(bone?) } else { None };
            session.edit(|doc| doc.follow(&[part], bone))?;
        }
    }
    Ok(())
}

const NO_POSE: &str = "this pose does not exist";

fn pose_at(rig: &Rig, i: usize) -> std::result::Result<String, String> {
    rig.poses().get(i).map(|p| p.name.clone()).ok_or_else(|| NO_POSE.into())
}

/// First numbered name that no saved pose has.
pub fn free_name(rig: &Rig, word: &str) -> String {
    let mut names = (1..).map(|n| format!("{word} {n}"));
    names.find(|name| rig.poses().iter().all(|p| p.name != *name)).unwrap_or_default()
}

fn create(ed: &mut Editor, session: &mut Session) -> Result {
    let ids = ed.riggable(session);
    if ids.is_empty() {
        return Err("select something first".into());
    }
    if ids.iter().any(|&id| session.doc().is_locked(id)) {
        return Err("the object is locked".into());
    }
    let (template, name) = (ed.rigging.template(), ed.i18n().t("rig.model"));
    let evaluator = &mut ed.evaluator;
    let root = session.edit(|doc| doc.add_rig(&ids, template, name, evaluator))?;
    session.selection = vec![root];
    ed.enter(Workspace::Rig);
    ed.rigging.mode = RigMode::Joints;
    ed.rigging.leave_bone();
    Ok(())
}
