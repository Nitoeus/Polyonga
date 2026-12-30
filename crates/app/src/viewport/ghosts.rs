//! Faint poses of the keys before and after the current frame.

use crate::editor::Editor;
use crate::workspace::Workspace;
use polyonga_core::{Clip, Evaluator, ObjectId, Session, Stance};
use polyonga_render::Ghost;
use std::sync::Arc;

/// The past is warm and the future is cold, which can be told apart with every kind of sight.
const COLORS: [[f32; 4]; 2] = [[0.96, 0.5, 0.16, 0.34], [0.25, 0.56, 1.0, 0.34]];

/// What the poses depend on.
#[derive(PartialEq)]
struct Source {
    revision: u64,
    root: ObjectId,
    clip: String,
    frames: [Option<u32>; 2],
}

#[derive(Default)]
pub struct Ghosts {
    /// On its own, so that the shown pose is not forgotten each time.
    evaluator: Evaluator,
    source: Option<Source>,
    shown: Vec<Ghost>,
}

impl Ghosts {
    pub fn shown(&self) -> &[Ghost] {
        &self.shown
    }

    pub fn update(&mut self, ed: &Editor, session: &Session) -> &[Ghost] {
        let state = &ed.animating;
        let is_on = state.shows_ghosts && !state.is_playing && ed.workspace == Workspace::Animate;
        let Some((root, rig, clip)) = ed.chosen_clip(session).filter(|_| is_on) else {
            *self = Self::default();
            return &[];
        };
        let frames = neighbors(&clip, state.frame.round() as u32);
        let source = Source { revision: session.revision(), root, clip: clip.name.clone(), frames };
        if self.source.as_ref() != Some(&source) {
            let doc = session.doc();
            let parts = doc.subtree(root);
            self.shown.clear();
            for (frame, color) in frames.into_iter().zip(COLORS) {
                let Some(frame) = frame else { continue };
                let pose = Arc::new(rig.at_frame(&clip, frame as f32));
                let stance = |id| if id == root { Stance::As(pose.clone()) } else { Stance::Own };
                let model = self.evaluator.scene_with(doc, stance).into_iter();
                let model = model.filter(|i| !i.is_operand && parts.contains(&i.id));
                self.shown.extend(model.map(|instance| Ghost { instance, color }));
            }
            self.source = Some(source);
        }
        &self.shown
    }
}

/// Frames of the closest keys before and after a frame.
fn neighbors(clip: &Clip, frame: u32) -> [Option<u32>; 2] {
    // The end of a clip that repeats is its start.
    let place = |f: u32| if clip.loops { f % clip.length } else { f };
    let [before, after] = [false, true].map(|next| clip.next_key(frame, next).filter(|&f| place(f) != place(frame)));
    [before, after.filter(|_| after != before)]
}
