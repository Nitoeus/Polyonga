//! Keys of the chosen clip along its frames.

mod axis;
mod input;
mod rows;
mod transport;

use crate::editor::Editor;
use axis::Axis;
use eframe::egui::{Rect, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use input::Drag;
use polyonga_core::{Clip, Session};
use rows::{ROW, Row};
pub use transport::seconds;

const RULER: f32 = 24.0;

pub struct Timeline {
    /// Frames on the screen in the last picture.
    pub axis: Axis,
    /// How much larger than the whole clip it is shown.
    zoom: f32,
    first: f32,
    drag: Option<Drag>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self { axis: Axis::default(), zoom: 1.0, first: 0.0, drag: None }
    }
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let Some((_, rig, clip)) = ed.chosen_clip(session) else { return };
    let (i18n, theme) = (ed.i18n(), ed.theme());
    transport::show(ui, ed, session, &clip);
    ui.add_space(2.0);
    let area = ui.available_rect_before_wrap();
    let names = if area.width() < 520.0 { 84.0 } else { 136.0 };
    // Half a key fits next to the first and to the last frame.
    let track = Rect::from_min_max(pos2(area.left() + names, area.top()), area.max - vec2(14.0, 0.0));
    let axis = fit(ui, ed, &clip, track, area);

    let (ruler, response) = ui.allocate_exact_size(vec2(area.width(), RULER), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(eframe::egui::Role::Slider, true, i18n.t("anim.ruler")));
    if let Some(pos) = response.interact_pointer_pos()
        && (response.is_pointer_button_down_on() || response.clicked())
    {
        ed.animating.seek(axis.frame(pos.x).clamp(0.0, clip.length as f32));
    }
    let rows = Row::list(&rig, &clip, ed.rigging.bone, i18n);
    let below = area.with_min_y(ruler.bottom());
    let mut content = ui.new_child(UiBuilder::new().max_rect(below));
    ScrollArea::vertical().auto_shrink(false).id_salt("keys").show(&mut content, |ui| {
        let size = vec2(ui.available_width(), (rows.len() as f32 * ROW).max(below.height()));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(eframe::egui::Role::Canvas, true, i18n.t("anim.timeline")));
        let result = input::update(ui, &response, rect, track.left(), &rows, ed, session);
        ed.report(result);
        // The keys can have moved.
        let clip = ed.chosen_clip(session).map_or(clip.clone(), |(_, _, clip)| clip);
        rows::paint(ui, rect, track, &rows, ed, &clip);
        input::paint_box(ui, rect, ed);
    });
    ui.advance_cursor_after_rect(area);
    axis::paint_ruler(&ui.painter_at(area), ruler, track, &axis, &theme, clip.length);
    axis::paint_playhead(&ui.painter_at(area), area, track, &axis, &theme, ed.animating.frame);
}

/// Lets the wheel change which frames are visible.
fn fit(ui: &Ui, ed: &mut Editor, clip: &Clip, track: Rect, area: Rect) -> Axis {
    let last = clip.keys().map(|k| k.1).max().unwrap_or(0).max(clip.length) as f32;
    let (frame, is_playing) = (ed.animating.frame, ed.animating.is_playing);
    let state = &mut ed.animating.timeline;
    let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta().x));
    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|&p| area.contains(p) && ui.rect_contains_pointer(area));
    let make = |state: &Timeline| Axis {
        left: track.left(),
        per_frame: track.width().max(1.0) / last * state.zoom,
        first: state.first,
    };
    if let Some(pointer) = pointer {
        let held = make(state).frame(pointer.x);
        // At least ten frames stay visible.
        state.zoom = (state.zoom * zoom).clamp(1.0, (last / 10.0).max(1.0));
        let axis = make(state);
        state.first = held - (pointer.x - axis.left) / axis.per_frame - scroll / axis.per_frame;
    }
    let visible = last / state.zoom;
    if is_playing && !(state.first..=state.first + visible).contains(&frame) {
        state.first = frame;
    }
    state.first = state.first.clamp(0.0, last - visible);
    state.axis = make(state);
    state.axis
}
