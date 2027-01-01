//! Commands for clips.

use crate::editor::Editor;
use crate::workspace::Workspace;
use polyonga_core::clip::Key;
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::{Easing, Rig, Session, Starter};
use serde::{Deserialize, Serialize};

type Result<T = ()> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimAction {
    /// Starts a clip with the current pose.
    Add,
    /// Starts one for shape keys, with a small skeleton that holds it.
    Shapes,
    /// Adds a ready movement.
    Starter(Starter),
    /// Swaps left and right in the whole clip.
    Mirror,
    /// Lets the end run into the start.
    Join,
    /// Places in the list.
    Choose(usize),
    Duplicate(usize),
    Remove(usize),
    /// Plays, or stops.
    Play,
    /// Goes on or back by some frames.
    Step(i32),
    /// To the next or to the last key.
    Jump(bool),
    Start,
    End,
    /// Writes the shown pose into the current frame.
    Key,
    DeleteKeys,
    Ease(Easing),
    /// Whether poses become keys at once.
    ToggleAuto,
    /// Whether the poses around the current frame are shown.
    ToggleGhosts,
}

pub(super) fn run(ed: &mut Editor, session: &mut Session, action: AnimAction) -> Result {
    if action == AnimAction::Shapes {
        return animate_shapes(ed, session);
    }
    let (root, rig) = ed.rig_target(session).ok_or("select a model with a skeleton first")?;
    let name_at = |i: usize| rig.clips().get(i).map(|c| c.name.clone()).ok_or("this clip does not exist");
    ed.enter(Workspace::Animate);
    ed.follow_clip(session);
    match action {
        AnimAction::Shapes => {}
        AnimAction::Add => {
            let name = free_clip_name(&rig, ed.i18n().t("anim.clip"));
            session.edit(|doc| doc.edit_rig(root, |rig| rig.add_clip(&name)))?;
            ed.animating.clip = Some(name);
        }
        AnimAction::Starter(starter) => {
            let word = ed.i18n().sub("anim", starter.kind());
            let name = if rig.clip(word).is_none() { word.into() } else { free_clip_name(&rig, word) };
            let unit = session.doc().rig_space(root).unit;
            session.edit(|doc| doc.edit_rig(root, |rig| rig.add_starter(starter, &name, unit)))?;
            ed.animating.clip = Some(name);
        }
        AnimAction::Mirror => {
            let name = ed.chosen_clip(session).ok_or("add a clip first")?.2.name.clone();
            ed.animating.stop();
            let shapes: Vec<String> = session.doc().morph_names(root).into_keys().map(str::to_owned).collect();
            session.edit(|doc| doc.edit_rig(root, |rig| rig.mirror_clip(&name, &shapes)))?;
        }
        AnimAction::Join => ed.edit_clip(session, |clip| {
            clip.join();
            Ok(())
        })?,
        AnimAction::Choose(i) => ed.animating.clip = Some(name_at(i)?),
        AnimAction::Duplicate(i) => {
            let (old, new) = (name_at(i)?, free_clip_name(&rig, &name_at(i)?));
            session.edit(|doc| doc.edit_rig(root, |rig| rig.copy_clip(&old, &new)))?;
            ed.animating.clip = Some(new);
        }
        AnimAction::Remove(i) => {
            let name = name_at(i)?;
            session.edit(|doc| doc.edit_rig(root, |rig| rig.delete_clip(&name)))?;
        }
        AnimAction::Play if ed.animating.is_playing => ed.animating.stop(),
        AnimAction::Play => ed.animating.is_playing = ed.chosen_clip(session).is_some(),
        AnimAction::Step(by) => {
            let clip = ed.chosen_clip(session).ok_or("add a clip first")?.2;
            let (frame, length) = (ed.animating.frame.round() as i32 + by, clip.length as i32);
            // Goes around like the clip itself.
            let frame = if clip.loops { frame.rem_euclid(length + 1) } else { frame.clamp(0, length) };
            ed.animating.seek(frame as f32);
        }
        AnimAction::Jump(is_forward) => {
            let clip = ed.chosen_clip(session).ok_or("add a clip first")?.2;
            if let Some(frame) = clip.next_key(ed.animating.frame.round() as u32, is_forward) {
                ed.animating.seek(frame as f32);
            }
        }
        AnimAction::Start => ed.animating.seek(0.0),
        AnimAction::End => {
            let length = ed.chosen_clip(session).map_or(0, |(_, _, clip)| clip.length);
            ed.animating.seek(length as f32);
        }
        AnimAction::Key => ed.add_key(session)?,
        AnimAction::DeleteKeys => {
            let keys = std::mem::take(&mut ed.animating.keys);
            ed.edit_clip(session, |clip| {
                clip.delete_keys(&keys);
                Ok(())
            })?;
        }
        AnimAction::Ease(easing) => {
            let keys = ed.animating.keys.clone();
            ed.edit_clip(session, |clip| {
                clip.ease(&keys, easing);
                Ok(())
            })?;
        }
        AnimAction::ToggleAuto => ed.animating.is_auto = !ed.animating.is_auto,
        AnimAction::ToggleGhosts => ed.animating.shows_ghosts = !ed.animating.shows_ghosts,
    }
    Ok(())
}

/// Clips belong to skeletons. A model that only changes its shape gets one with a single bone.
fn animate_shapes(ed: &mut Editor, session: &mut Session) -> Result {
    let ids = ed.riggable(session);
    if ids.iter().any(|&id| session.doc().is_locked(id)) {
        return Err("the object is locked".into());
    }
    let (model, clip) = (ed.i18n().t("rig.model"), format!("{} 1", ed.i18n().t("anim.clip")));
    let evaluator = &mut ed.evaluator;
    let root = session.edit(|doc| {
        let root = doc.add_rig(&ids, Template::Chain(1), model, evaluator)?;
        doc.edit_rig(root, |rig| rig.add_clip(&clip))?;
        Ok(root)
    })?;
    session.selection = vec![root];
    ed.enter(Workspace::Animate);
    ed.animating.clip = Some(clip);
    Ok(())
}

/// First numbered name that no clip has. A number at the end of the word goes on.
fn free_clip_name(rig: &Rig, word: &str) -> String {
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let mut names = (1..).map(|n| format!("{word} {n}"));
    names.find(|name| rig.clip(name).is_none()).unwrap_or_default()
}

/// Keys on the clipboard. The names of the bones and shape keys let them fit to other models.
#[derive(Serialize, Deserialize)]
struct CopiedKeys {
    format: String,
    keys: Vec<(String, Key)>,
    #[serde(default)]
    shapes: Vec<(String, Key)>,
}

const FORMAT: &str = "polyonga keys";

pub(super) fn copy(ed: &mut Editor, session: &Session) -> Result {
    let (_, rig, clip) = ed.chosen_clip(session).ok_or("add a clip first")?;
    if ed.animating.keys.is_empty() {
        return Err("select keys on the timeline first".into());
    }
    let all = clip.copy_keys(&ed.animating.keys);
    let keys = all.iter().filter_map(|(id, key)| Some((rig.get(*id)?.name.clone(), *key))).collect();
    let shapes = all.iter().filter_map(|(id, key)| Some((rig.shape(*id)?.name.clone(), *key))).collect();
    let copied = CopiedKeys { format: FORMAT.into(), keys, shapes };
    ed.copied = Some(serde_json::to_string(&copied).map_err(|e| e.to_string())?);
    Ok(())
}

/// Puts keys in at the current frame. Returns `false` when the text holds something else.
pub(super) fn paste(ed: &mut Editor, session: &mut Session, text: &str) -> Result<bool> {
    let Some(copied) = serde_json::from_str::<CopiedKeys>(text).ok().filter(|c| c.format == FORMAT) else {
        return Ok(false);
    };
    let (root, rig, clip) = ed.chosen_clip(session).ok_or("add a clip first")?;
    let known = session.doc().morph_names(root);
    let shapes: Vec<_> = copied.shapes.iter().filter(|(name, _)| known.contains_key(name.as_str())).collect();
    let bones = copied.keys.iter().filter_map(|(name, key)| Some((rig.find(name)?.id, *key)));
    let mut keys: Vec<_> = bones.collect();
    if keys.is_empty() && shapes.is_empty() {
        return Err("this skeleton has none of the copied bones".into());
    }
    ed.animating.stop();
    let frame = ed.animating.frame as u32;
    ed.animating.keys = session.edit(|doc| {
        doc.edit_rig(root, |rig| {
            for (name, key) in shapes {
                keys.push((rig.shape_id(name)?, *key));
            }
            rig.edit_clip(&clip.name, |clip| Ok(clip.paste_keys(&keys, frame)))
        })
    })?;
    Ok(true)
}
