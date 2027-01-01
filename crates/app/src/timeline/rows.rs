//! One line for every bone and shape key that takes part, below one for all of them.

use crate::editor::Editor;
use crate::i18n::I18n;
use crate::rigging::bone_name;
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, TextStyle, Ui, pos2, vec2};
use polyonga_core::{BoneId, Clip, Easing, KeyId, Rig};
use std::collections::BTreeSet;

pub const ROW: f32 = 22.0;
/// Distance in points in which a key is grabbed.
const NEAR: f32 = 7.0;

pub struct Row {
    /// Number of the bone or the shape key. All of them together without one.
    pub bone: Option<BoneId>,
    name: String,
    frames: Vec<u32>,
}

impl Row {
    pub fn list(rig: &Rig, clip: &Clip, selected: Option<BoneId>, i18n: I18n) -> Vec<Self> {
        let all: BTreeSet<u32> = clip.keys().map(|k| k.1).collect();
        let mut rows = vec![Self { bone: None, name: i18n.t("anim.all").into(), frames: all.into_iter().collect() }];
        for bone in rig.bones() {
            let track = clip.track(bone.id);
            if track.is_some() || selected == Some(bone.id) {
                let frames = track.map_or(Vec::new(), |t| t.keys().iter().map(|k| k.frame).collect());
                rows.push(Self { bone: Some(bone.id), name: bone_name(i18n, &bone.name), frames });
            }
        }
        let shapes = rig.shapes().iter().filter_map(|shape| Some((shape, clip.track(shape.id)?)));
        rows.extend(shapes.map(|(shape, track)| Self {
            bone: Some(shape.id),
            name: shape.name.clone(),
            frames: track.keys().iter().map(|k| k.frame).collect(),
        }));
        rows
    }

    /// Keys of a frame.
    pub fn keys_at(&self, clip: &Clip, frame: u32) -> Vec<KeyId> {
        match self.bone {
            Some(bone) => vec![(bone, frame)],
            None => clip.keys().filter(|k| k.1 == frame).collect(),
        }
    }

    /// Frame of the key that is closest to the pointer.
    pub fn frame_at(&self, x: f32, place: impl Fn(f32) -> f32) -> Option<u32> {
        let near = self.frames.iter().map(|&f| ((place(f as f32) - x).abs(), f)).filter(|n| n.0 <= NEAR);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
    }

    pub fn frames(&self) -> &[u32] {
        &self.frames
    }
}

pub fn paint(ui: &Ui, rect: Rect, track: Rect, rows: &[Row], ed: &Editor, clip: &Clip) {
    let theme = ed.theme();
    let axis = ed.animating.timeline.axis;
    let clipped = ui.clip_rect().intersect(rect);
    let painter = ui.painter_at(clipped);
    let on_track = painter.with_clip_rect(clipped.with_min_x(track.left() - 8.0));
    for frame in axis.marks(track.right()) {
        let line = Stroke::new(1.0, theme.hover.gamma_multiply(0.45));
        on_track.vline(axis.x(frame as f32), clipped.y_range(), line);
    }
    let font = TextStyle::Body.resolve(ui.style());
    for (i, row) in rows.iter().enumerate() {
        let top = rect.top() + i as f32 * ROW;
        let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), ROW));
        let is_current = row.bone.is_some() && row.bone == ed.rigging.bone;
        if is_current {
            painter.rect_filled(line.shrink2(vec2(0.0, 1.0)), 5.0, theme.accent.gamma_multiply(0.22));
        }
        let color = if row.bone.is_none() { theme.weak } else { theme.text };
        let name = painter.with_clip_rect(clipped.with_max_x(track.left() - 12.0));
        name.text(line.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, &row.name, font.clone(), color);
        if let (Some(&first), Some(&last)) = (row.frames.first(), row.frames.last()) {
            let bar = Rect::from_x_y_ranges(
                axis.x(first as f32)..=axis.x(last as f32),
                line.center().y - 1.5..=line.center().y + 1.5,
            );
            on_track.rect_filled(bar, 1.5, theme.hover);
        }
        for &frame in &row.frames {
            let keys = row.keys_at(clip, frame);
            let is_selected = keys.iter().any(|k| ed.animating.keys.contains(k));
            let color = match (is_selected, row.bone) {
                (true, _) => theme.selected,
                (false, None) => theme.weak,
                (false, Some(_)) => theme.accent,
            };
            let color = if frame > clip.length { color.gamma_multiply(0.35) } else { color };
            let holds = row.bone.and_then(|b| clip.track(b)?.key(frame)).is_some_and(|k| k.easing == Easing::Hold);
            mark(&on_track, pos2(axis.x(frame as f32), line.center().y), color, holds);
        }
    }
    // What lies after the end does not play.
    let end = axis.x(clip.length as f32) + 7.0;
    if end < track.right() {
        on_track.rect_filled(clipped.with_min_x(end), 0.0, theme.panel.gamma_multiply(0.55));
    }
}

/// A square for keys that hold, and otherwise one that stands on its corner.
fn mark(painter: &Painter, at: Pos2, color: Color32, holds: bool) {
    let points = if holds {
        [vec2(-4.0, -4.0), vec2(4.0, -4.0), vec2(4.0, 4.0), vec2(-4.0, 4.0)]
    } else {
        [vec2(0.0, -6.0), vec2(6.0, 0.0), vec2(0.0, 6.0), vec2(-6.0, 0.0)]
    };
    let points = points.map(|p| at + p).to_vec();
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}
