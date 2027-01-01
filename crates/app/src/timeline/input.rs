//! Selecting and moving keys with the mouse.

use super::rows::{ROW, Row};
use crate::editor::Editor;
use eframe::egui::{CursorIcon, PointerButton, Pos2, Rect, Response, Ui};
use polyonga_core::{BoneId, Clip, KeyId, Session};
use std::sync::Arc;

pub enum Drag {
    /// Moves keys, always from where they were at the start.
    Keys { clip: Arc<Clip>, keys: Vec<KeyId>, from: f32, by: i32 },
    /// Selects the keys inside of a box, with those that were selected before.
    Box { from: Pos2, to: Pos2, kept: Vec<KeyId> },
}

pub fn update(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    left: f32,
    rows: &[Row],
    ed: &mut Editor,
    session: &mut Session,
) -> Result<(), String> {
    let Some((_, _, clip)) = ed.chosen_clip(session) else { return Ok(()) };
    let axis = ed.animating.timeline.axis;
    let row_at = |pos: Pos2| rows.get(((pos.y - rect.top()) / ROW).max(0.0) as usize);
    let keys_at = |pos: Pos2| {
        let row = row_at(pos).filter(|_| pos.x > left - 10.0)?;
        row.frame_at(pos.x, |f| axis.x(f)).map(|frame| (frame, row.keys_at(&clip, frame)))
    };
    let adds = ui.input(|i| i.modifiers.command || i.modifiers.shift);
    let Some(pos) = response.interact_pointer_pos().or(response.hover_pos()) else {
        ed.animating.timeline.drag = None;
        return Ok(());
    };
    if response.drag_started_by(PointerButton::Primary) {
        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
        ed.animating.stop();
        let selected = &mut ed.animating.keys;
        ed.animating.timeline.drag = Some(match keys_at(origin) {
            Some((_, keys)) => {
                if !keys.iter().all(|k| selected.contains(k)) {
                    select(selected, &keys, adds);
                }
                Drag::Keys { clip: clip.clone(), keys: selected.clone(), from: axis.frame(origin.x), by: 0 }
            }
            None => Drag::Box { from: origin, to: origin, kept: if adds { selected.clone() } else { Vec::new() } },
        });
    }
    match &mut ed.animating.timeline.drag {
        Some(Drag::Keys { clip, keys, from, by }) => {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            let wanted = (axis.frame(pos.x) - *from).round() as i32;
            if wanted != *by {
                *by = wanted;
                let (start, keys) = (clip.clone(), keys.clone());
                let moved = ed.edit_clip(session, |clip| {
                    clip.clone_from(&start);
                    Ok(clip.move_keys(&keys, wanted))
                })?;
                ed.animating.keys = keys.iter().map(|&(b, f)| (b, f.saturating_add_signed(moved))).collect();
            }
        }
        Some(Drag::Box { from, to, kept }) => {
            *to = pos;
            let area = Rect::from_two_pos(*from, pos);
            let mut keys = kept.clone();
            for (i, row) in rows.iter().enumerate() {
                let y = rect.top() + (i as f32 + 0.5) * ROW;
                let inside = row.frames().iter().filter(|&&f| area.contains(Pos2::new(axis.x(f as f32), y)));
                inside.for_each(|&f| keys.extend(row.keys_at(&clip, f)));
            }
            keys.sort_unstable();
            keys.dedup();
            ed.animating.keys = keys;
        }
        None if response.clicked() => {
            let rig = ed.rig_target(session).map(|(_, rig)| rig);
            let is_bone = |id: &BoneId| rig.as_ref().is_some_and(|rig| rig.get(*id).is_some());
            let bone = row_at(pos).and_then(|r| r.bone).filter(is_bone);
            match keys_at(pos) {
                Some((frame, keys)) => {
                    select(&mut ed.animating.keys, &keys, adds);
                    if !adds {
                        ed.animating.seek(frame.min(clip.length) as f32);
                    }
                }
                None => {
                    ed.animating.keys.clear();
                    if pos.x > left - 10.0 {
                        ed.animating.seek(axis.frame(pos.x).clamp(0.0, clip.length as f32));
                    }
                }
            }
            ed.rigging.bone = bone.or(ed.rigging.bone);
        }
        None => {
            if keys_at(pos).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        ed.animating.timeline.drag = None;
    }
    Ok(())
}

/// With a key held down, keys are added, or taken away when all of them were selected.
fn select(selected: &mut Vec<KeyId>, keys: &[KeyId], adds: bool) {
    if !adds {
        *selected = keys.to_vec();
    } else if keys.iter().all(|k| selected.contains(k)) {
        selected.retain(|k| !keys.contains(k));
    } else {
        selected.extend(keys.iter().filter(|k| !selected.contains(k)).copied().collect::<Vec<_>>());
    }
}

pub fn paint_box(ui: &Ui, rect: Rect, ed: &Editor) {
    if let Some(Drag::Box { from, to, .. }) = &ed.animating.timeline.drag {
        let color = ed.theme().accent.gamma_multiply(0.22);
        ui.painter_at(rect).rect_filled(Rect::from_two_pos(*from, *to), 2.0, color);
    }
}
