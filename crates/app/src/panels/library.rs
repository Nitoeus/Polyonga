use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::placing::shape_part;
use crate::theme::{RADIUS, Theme};
use crate::thumbnails::Thumbnails;
use crate::widgets::{name, text_field, wide_icon_button};
use eframe::egui::{
    Align, Color32, ComboBox, FontId, Rect, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo, pos2, text::LayoutJob, vec2,
};
use polyonga_core::Session;
use polyonga_core::geometry::Shape;
use polyonga_core::library::Part;
use polyonga_render::Renderer;

/// Narrowest tile before the panel gets another column.
const TILE: f32 = 116.0;
const PICTURE: f32 = 88.0;
const GAP: f32 = 8.0;

pub fn parts(ui: &mut Ui, ed: &mut Editor, thumbs: &mut Thumbnails, renderer: &mut Renderer) {
    let i18n = ed.i18n();
    text_field(ui, i18n.t("parts.search"), &mut ed.search, i18n.t("parts.search"));
    let search = ed.search.trim().to_lowercase();
    if search.is_empty() {
        let current = ed.library.kits.iter().find(|k| k.id == ed.kit).or(ed.library.kits.first());
        let label = current.map_or("", |k| k.name.get(i18n.0)).to_owned();
        let kits = ComboBox::from_id_salt("kit").selected_text(label).width(ui.available_width()).height(400.0);
        let list = kits.show_ui(ui, |ui| {
            for kit in &ed.library.kits {
                ui.selectable_value(&mut ed.kit, kit.id.clone(), kit.name.get(i18n.0));
            }
        });
        name(ui, &list.response, i18n.t("part.kit"));
    }
    let kits = ed.library.kits.iter();
    let shown: Vec<(String, Part)> = kits
        .filter(|k| !search.is_empty() || k.id == ed.kit)
        .flat_map(|k| k.parts.iter().map(move |p| (format!("{}/{}", k.id, p.id), p.clone())))
        .filter(|(_, p)| search.is_empty() || p.name.get(i18n.0).to_lowercase().contains(&search))
        .collect();
    if shown.is_empty() {
        ui.weak(i18n.t("parts.nothing"));
    }
    let active = ed.placing.as_ref().map(|p| p.part.id.clone());
    ui.add_space(2.0);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let size = tile_size(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            for (key, part) in &shown {
                let selected = active.as_ref() == Some(&part.id);
                if tile(ui, &ed.theme(), size, thumbs, renderer, key, part, part.name.get(i18n.0), selected) {
                    ed.act(Action::Place(part.clone()));
                }
            }
        });
    });
}

pub fn shapes(ui: &mut Ui, ed: &mut Editor, session: &Session, thumbs: &mut Thumbnails, renderer: &mut Renderer) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if wide_icon_button(ui, &theme, Icon::Pencil, i18n.t("draw.open")).clicked() {
        ed.act(Action::Draw(Box::default()));
    }
    let color = session.doc().palette.get(ed.active_swatch(session)).name.clone();
    ui.add_space(2.0);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let size = tile_size(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            for shape in Shape::all() {
                let name = i18n.sub("shape", shape.kind());
                let key = format!("shape:{}", shape.kind());
                // The picture always uses one color, or it would be drawn again for every choice.
                let picture = shape_part(shape.clone(), i18n, "teal");
                if tile(ui, &theme, size, thumbs, renderer, &key, &picture, name, false) {
                    ed.act(Action::Place(shape_part(shape, i18n, &color)));
                }
            }
        });
    });
}

/// Tiles fill the width, with at least two of them side by side.
fn tile_size(ui: &Ui) -> Vec2 {
    let width = ui.available_width();
    let columns = ((width + GAP) / (TILE + GAP)).floor().max(2.0);
    let tile = ((width - GAP * (columns - 1.0)) / columns).floor();
    vec2(tile, PICTURE + if tile < TILE { 42.0 } else { 32.0 })
}

#[expect(clippy::too_many_arguments)]
fn tile(
    ui: &mut Ui,
    theme: &Theme,
    size: Vec2,
    thumbs: &mut Thumbnails,
    renderer: &mut Renderer,
    key: &str,
    part: &Part,
    title: &str,
    selected: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() || selected { theme.hover } else { theme.raised };
        ui.painter().rect_filled(rect, RADIUS + 2, fill);
        if selected {
            let mark = Rect::from_min_size(rect.left_bottom() - vec2(0.0, 3.0), vec2(rect.width(), 3.0));
            ui.painter().rect_filled(mark.shrink2(vec2(10.0, 0.0)), 1.5, theme.accent);
        }
        let picture =
            Rect::from_center_size(rect.center_top() + vec2(0.0, 5.0 + PICTURE / 2.0), vec2(PICTURE, PICTURE));
        if let Some(texture) = thumbs.get(ui.ctx(), renderer, key, part) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture, picture, uv, Color32::WHITE);
        }
        let painter = ui.painter_at(rect.shrink2(vec2(4.0, 0.0)));
        // Narrow tiles use two lines instead of cutting the name off.
        let mut job = LayoutJob::simple(title.to_owned(), FontId::proportional(12.0), theme.text, rect.width() - 10.0);
        job.wrap.max_rows = 2;
        job.halign = Align::Center;
        let galley = painter.layout_job(job);
        let middle = (picture.bottom() + rect.bottom()) / 2.0 - 2.0;
        painter.galley(pos2(rect.center().x, middle - galley.size().y / 2.0), galley, theme.text);
    }
    response.on_hover_text(title).clicked()
}
