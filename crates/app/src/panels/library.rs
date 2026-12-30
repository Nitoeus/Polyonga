use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::placing::shape_part;
use crate::theme::{RADIUS, Theme};
use crate::thumbnails::Thumbnails;
use crate::widgets::{chip, name, text_field, wide_icon_button};
use eframe::egui::{
    Align, Color32, ComboBox, FontId, Rect, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo, pos2, text::LayoutJob, vec2,
};
use polyonga_core::Session;
use polyonga_core::geometry::Shape;
use polyonga_core::library::Part;
use polyonga_render::Renderer;

/// Stands for the shapes where a kit is chosen.
pub const SHAPES: &str = ":shapes";
/// Narrowest tile before the panel gets another column.
const TILE: f32 = 116.0;
const PICTURE: f32 = 88.0;
const GAP: f32 = 8.0;

/// Everything that can be added: shapes and the parts of all kits.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, thumbs: &mut Thumbnails, renderer: &mut Renderer) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    text_field(ui, i18n.t("parts.search"), &mut ed.search, i18n.t("parts.search"));
    let search = ed.search.trim().to_lowercase();
    if search.is_empty() {
        ui.add_space(2.0);
        categories(ui, ed);
    }
    ui.add_space(2.0);
    if search.is_empty()
        && ed.kit == SHAPES
        && wide_icon_button(ui, &theme, Icon::Pencil, i18n.t("draw.open")).clicked()
    {
        ed.act(Action::Draw(Box::default()));
    }
    // Shapes get the active color; their pictures always use the same one, or they would be
    // drawn again for every choice.
    let color = session.doc().palette.get(ed.active_swatch(session)).name.clone();
    let is_match = |name: &str| search.is_empty() || name.to_lowercase().contains(&search);
    let mut items = Vec::new();
    if !search.is_empty() || ed.kit == SHAPES {
        for shape in Shape::all() {
            let name = i18n.sub("shape", shape.kind());
            if is_match(name) {
                let picture = shape_part(shape.clone(), i18n, "teal");
                let key = format!("shape:{}", shape.kind());
                items.push(Item { key, picture, part: Some(shape_part(shape, i18n, &color)), name: name.into() });
            }
        }
    }
    for kit in ed.library.kits.iter().filter(|k| !search.is_empty() || k.id == ed.kit) {
        for part in kit.parts.iter().filter(|p| is_match(p.name.get(i18n.0))) {
            let name = part.name.get(i18n.0).to_owned();
            items.push(Item { key: format!("{}/{}", kit.id, part.id), picture: part.clone(), part: None, name });
        }
    }
    if items.is_empty() {
        ui.weak(i18n.t("parts.nothing"));
    }
    let active = ed.placing.as_ref().map(|p| p.part.id.clone());
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let size = tile_size(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            for item in items {
                let selected = active.as_ref() == Some(&item.picture.id);
                if tile(ui, &theme, size, thumbs, renderer, &item, selected) {
                    ed.act(Action::Place(item.part.unwrap_or(item.picture)));
                }
            }
        });
    });
}

struct Item {
    /// Name of the picture, which is kept.
    key: String,
    picture: Part,
    /// What is placed, when it looks different from the picture.
    part: Option<Part>,
    name: String,
}

/// Shapes and kits as a row of buttons, or as a list where that would take too much room.
fn categories(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let kits = ed.library.kits.iter().map(|k| (k.id.clone(), k.name.get(i18n.0).to_owned()));
    let all: Vec<_> = std::iter::once((SHAPES.to_owned(), i18n.t("tab.shapes").to_owned())).chain(kits).collect();
    if ui.available_width() > 220.0 && all.len() <= 14 {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            ui.spacing_mut().button_padding.x = 9.0;
            for (id, title) in &all {
                if chip(ui, &theme, title, ed.kit == *id).clicked() {
                    ed.kit.clone_from(id);
                }
            }
        });
        return;
    }
    let label = all.iter().find(|(id, _)| *id == ed.kit).map_or("", |(_, title)| title).to_owned();
    let list = ComboBox::from_id_salt("kit").selected_text(label).width(ui.available_width()).height(400.0);
    let list = list.show_ui(ui, |ui| {
        for (id, title) in all {
            ui.selectable_value(&mut ed.kit, id, title);
        }
    });
    name(ui, &list.response, i18n.t("part.kit"));
}
/// Tiles fill the width, with at least two of them side by side.
fn tile_size(ui: &Ui) -> Vec2 {
    let width = ui.available_width();
    let columns = ((width + GAP) / (TILE + GAP)).floor().max(2.0);
    let tile = ((width - GAP * (columns - 1.0)) / columns).floor();
    vec2(tile, PICTURE + if tile < TILE { 42.0 } else { 32.0 })
}

fn tile(
    ui: &mut Ui,
    theme: &Theme,
    size: Vec2,
    thumbs: &mut Thumbnails,
    renderer: &mut Renderer,
    item: &Item,
    selected: bool,
) -> bool {
    let title = item.name.as_str();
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
        if let Some(texture) = thumbs.get(ui.ctx(), renderer, &item.key, &item.picture) {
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
