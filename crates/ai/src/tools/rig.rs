//! Skeletons and poses.

use super::describe::short;
use super::schema::{ToolDef, about, ids, object, one_of, steps, whole};
use super::{ToolOutput, Toolbox};
use glam::{EulerRot, Quat, Vec3};
use polyonga_core::geometry::rig::fit::{LONGEST_CHAIN, Template};
use polyonga_core::rig::End;
use polyonga_core::{BoneId, Document, ObjectId, Rig};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeRig {
    ids: Vec<ObjectId>,
    fit: Option<Fit>,
    count: Option<usize>,
    #[serde(default)]
    changes: Vec<Change>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Fit {
    Person,
    Animal,
    Chain,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Side {
    Head,
    #[default]
    Tail,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Joint {
        bone: String,
        #[serde(default)]
        end: Side,
        to: Vec3,
        both_sides: Option<bool>,
    },
    Add {
        parent: String,
        name: Option<String>,
        to: Option<Vec3>,
        both_sides: Option<bool>,
    },
    Delete {
        bone: String,
        both_sides: Option<bool>,
    },
    Rename {
        bone: String,
        name: String,
    },
    MirrorSide {
        bone: String,
    },
    Follow {
        ids: Vec<ObjectId>,
        bone: Option<String>,
    },
    Turn {
        bone: String,
        angles: Vec3,
        both_sides: Option<bool>,
    },
    Reach {
        bone: String,
        to: Vec3,
        both_sides: Option<bool>,
    },
    Shift {
        by: Vec3,
    },
    Reset {
        bone: Option<String>,
    },
    MirrorPose,
    SavePose {
        name: String,
    },
    ApplyPose {
        name: String,
        #[serde(default)]
        mirrored: bool,
    },
    RenamePose {
        pose: String,
        name: String,
    },
    DeletePose {
        name: String,
    },
    Remove,
}

const CHANGES: [&str; 16] = [
    "joint",
    "add",
    "delete",
    "rename",
    "mirror_side",
    "follow",
    "remove",
    "turn",
    "reach",
    "shift",
    "reset",
    "mirror_pose",
    "save_pose",
    "apply_pose",
    "rename_pose",
    "delete_pose",
];

pub(super) fn definition() -> ToolDef {
    ToolDef::edits(
        "rig",
        "Puts a skeleton into a model that faces +z, and poses it. Read the topic rig first.",
        object(
            json!({
                "ids": ids(),
                "fit": one_of(&["person", "animal", "chain"]),
                "count": whole(1, LONGEST_CHAIN as u32),
                "changes": about(steps("type", &CHANGES), "Such as {\"type\":\"turn\",\"bone\":\"head\",\"angles\":[0,30,0]}."),
            }),
            &["ids"],
        ),
    )
    .more(&["count"])
}

pub(super) fn find(rig: &Rig, name: &str) -> Result<BoneId, String> {
    let names = || rig.bones().iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ");
    rig.find(name).map(|b| b.id).ok_or_else(|| format!("there is no bone '{name}', only {}", names()))
}

fn change(doc: &mut Document, root: ObjectId, change: Change) -> Result<(), String> {
    let space = doc.rig_space(root);
    let local = |p: Vec3| space.from_world(p) / space.unit;
    if let Change::Remove = change {
        return doc.remove_rig(root);
    }
    if let Change::Follow { ids, bone } = &change {
        let rig = doc.rig_of(root).ok_or("this object has no skeleton")?.1;
        let bone = bone.as_ref().map(|b| find(rig, b)).transpose()?;
        if ids.iter().any(|&id| doc.rig_of(id).map(|r| r.0) != Some(root)) {
            return Err("only parts of the model can follow its bones".into());
        }
        return doc.follow(ids, bone);
    }
    doc.edit_rig(root, |rig| match change {
        Change::Joint { bone, end, to, both_sides } => {
            let end = if let Side::Head = end { End::Head } else { End::Tail };
            rig.move_joint(find(rig, &bone)?, end, local(to), both_sides.unwrap_or(true))
        }
        Change::Add { parent, name, to, both_sides } => {
            let is_symmetric = both_sides.unwrap_or(true);
            let bone = rig.add_bone(find(rig, &parent)?, is_symmetric)?;
            let twin = rig.twin(bone).map(|b| b.id).filter(|_| is_symmetric);
            if let Some(name) = name {
                rig.rename_bone(bone, &name)?;
                let other = name.strip_prefix("left_").map(|n| format!("right_{n}"));
                let other = other.or_else(|| name.strip_prefix("right_").map(|n| format!("left_{n}")));
                if let Some((twin, other)) = twin.zip(other) {
                    rig.rename_bone(twin, &other)?;
                }
            }
            to.map_or(Ok(()), |to| rig.move_joint(bone, End::Tail, local(to), is_symmetric))
        }
        Change::Delete { bone, both_sides } => rig.remove_bone(find(rig, &bone)?, both_sides.unwrap_or(true)),
        Change::Rename { bone, name } => rig.rename_bone(find(rig, &bone)?, &name),
        Change::MirrorSide { bone } => rig.mirror_side(find(rig, &bone)?),
        Change::Turn { bone, angles, both_sides } => {
            let [x, y, z] = angles.to_array().map(f32::to_radians);
            let turn = Quat::from_euler(EulerRot::YXZ, y, x, z);
            rig.set_turn(find(rig, &bone)?, turn, both_sides.unwrap_or(false))
        }
        Change::Reach { bone, to, both_sides } => {
            let target = space.from_world(to);
            rig.pull(find(rig, &bone)?, target, space.unit, None, both_sides.unwrap_or(false)).map(|_| ())
        }
        Change::Shift { by } => {
            let first = rig.bones().first().ok_or("this bone does not exist")?.id;
            rig.shift(first, space.to_world.inverse().transform_vector3(by))
        }
        Change::Reset { bone } => {
            let bone = bone.map(|b| find(rig, &b)).transpose()?;
            rig.reset_pose(bone);
            Ok(())
        }
        Change::MirrorPose => {
            rig.mirror_pose();
            Ok(())
        }
        Change::SavePose { name } => rig.save_pose(&name),
        Change::ApplyPose { name, mirrored } => rig.apply_pose(&name, mirrored),
        Change::RenamePose { pose, name } => rig.rename_pose(&pose, &name),
        Change::DeletePose { name } => rig.delete_pose(&name),
        Change::Follow { .. } | Change::Remove => Ok(()),
    })
}

/// Names of the saved poses.
pub(super) fn poses(rig: &Rig) -> Vec<&str> {
    rig.poses().iter().map(|p| p.name.as_str()).collect()
}

/// All bones with their places in the world.
pub(super) fn describe(doc: &Document, root: ObjectId, rig: &Rig) -> Value {
    let space = doc.rig_space(root);
    let world = |p: Vec3| short(space.to_world.transform_point3(p));
    let lines = rig.segments(space.unit).into_iter().zip(rig.posed(space.unit));
    let bones = rig.bones().iter().zip(lines).map(|(bone, (rest, posed))| {
        let mut out = json!({ "name": bone.name, "head": world(rest.head), "tail": world(rest.tail) });
        if let Some(parent) = bone.parent.and_then(|p| rig.get(p)) {
            out["parent"] = json!(parent.name);
        }
        if posed != rest {
            out["posed_head"] = json!(world(posed.head));
            out["posed_tail"] = json!(world(posed.tail));
        }
        out
    });
    bones.collect()
}

impl Toolbox {
    pub(super) fn rig(&mut self, args: ChangeRig) -> Result<ToolOutput, String> {
        let evaluator = &mut self.evaluator;
        let mut session = self.session.lock();
        session.set_gesture(false);
        let root = session.edit(|doc| {
            args.ids.iter().try_for_each(|&id| doc.require(id).map(|_| ()))?;
            let first = *args.ids.first().ok_or("this object has no skeleton")?;
            let root = match args.fit {
                Some(fit) => {
                    let template = match fit {
                        Fit::Person => Template::Person,
                        Fit::Animal => Template::Animal,
                        Fit::Chain => Template::Chain(args.count.unwrap_or(4)),
                    };
                    doc.add_rig(&args.ids, template, "model", evaluator)?
                }
                None => doc.rig_of(first).ok_or("this object has no skeleton; fit a template first")?.0,
            };
            args.changes.into_iter().try_for_each(|c| change(doc, root, c))?;
            Ok(root)
        })?;
        let doc = session.doc();
        let rig = doc.rig_of(root).map(|r| r.1);
        let (bones, saved) = (rig.map(|rig| describe(doc, root, rig)), rig.map(|rig| poses(rig)));
        Ok(ToolOutput::json(json!({ "id": root, "bones": bones, "poses": saved })))
    }
}
