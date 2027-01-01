use crate::actions::Action;
use crate::editor::{Editor, Tool};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::widgets::{icon_button, sized_icon_button, slider, tabs};
use eframe::egui::{
    self, Align2, Area, Color32, Context, Id, Order, Popup, PopupCloseBehavior, Rect, Response, Role, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2,
};
use polyonga_core::palette::{MAX_SWATCHES, Rgb};
use polyonga_core::{Finish, Palette, Session, Swatch};

pub fn color32(color: Rgb) -> Color32 {
    let [r, g, b] = color.0;
    Color32::from_rgb(r, g, b)
}

/// Clickable color square.
pub fn swatch_button(ui: &mut Ui, theme: &Theme, swatch: &Swatch, size: f32, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &swatch.name));
    // The ring of the selected color stays inside, so that neighbors keep their distance.
    let grown = if selected {
        rect.shrink(4.0)
    } else if response.hovered() {
        rect
    } else {
        rect.shrink(1.0)
    };
    let radius = if selected { 3.0 } else { 6.0 };
    if !swatch.is_solid() {
        // Light and dark squares show through.
        ui.painter().rect_filled(grown, radius, Color32::from_gray(240));
        let half = grown.size() / 2.0;
        for corner in [grown.min, grown.center()] {
            ui.painter().rect_filled(Rect::from_min_size(corner, half), 0.0, Color32::from_gray(120));
        }
    }
    let [r, g, b] = swatch.color.0;
    let color = Color32::from_rgba_unmultiplied(r, g, b, (swatch.opacity * 255.0).round() as u8);
    ui.painter().rect_filled(grown, radius, color);
    if swatch.metallic > 0.4 {
        // A light corner tells metals apart from plain colors.
        let shine = Rect::from_min_size(grown.min + vec2(3.0, 3.0), vec2(size * 0.32, size * 0.32));
        ui.painter().rect_filled(shine, 3.0, Color32::from_white_alpha(110));
    }
    if selected {
        ui.painter().rect_stroke(rect, 6.0, Stroke::new(2.0, theme.accent), StrokeKind::Inside);
    }
    response.on_hover_text(format!("{}  {}", swatch.name, swatch.color.hex()))
}

const SIZE: f32 = 18.0;
const GAP: f32 = 4.0;
/// Space around the bar and inside of it.
const AROUND: f32 = 24.0 + 12.0 + 6.0;
/// Rows after pressing the button for all colors, with a scroll bar for the rest.
const MOST_ROWS: usize = 8;

/// How the colors are laid out.
struct Rows {
    per_row: usize,
    count: usize,
    /// The buttons stand below each other, which leaves more room for colors.
    is_stacked: bool,
    /// Not all colors fit.
    has_more: bool,
}

impl Rows {
    /// Two rows, or three in a small window. Both have room for all standard colors.
    fn new(colors: usize, width: f32) -> Self {
        let fitting = |buttons: f32| (((width - AROUND - buttons) / (SIZE + GAP)) as usize).max(4);
        for (count, buttons, is_stacked) in [(2, 96.0, false), (3, 26.0, true)] {
            if colors <= count * fitting(buttons) {
                return Self { per_row: colors.div_ceil(count).max(4), count, is_stacked, has_more: false };
            }
        }
        Self { per_row: fitting(128.0), count: 2, is_stacked: false, has_more: true }
    }
}

/// Colors of the project, floating over the 3D view. Returns the covered area.
pub fn show(ctx: &Context, ed: &mut Editor, session: &mut Session, view: Rect) -> Rect {
    let theme = ed.theme();
    let rows = Rows::new(session.doc().palette.swatches.len(), view.width());
    let area = Area::new(Id::unique("palette")).order(Order::Middle).constrain_to(view);
    let area = area.pivot(Align2::CENTER_BOTTOM).fixed_pos(view.center_bottom() - vec2(0.0, 12.0));
    let response = area.show(ctx, |ui| {
        theme.float_frame().inner_margin(6).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                swatches(ui, ed, session, &rows);
                ui.add_space(4.0);
                if rows.is_stacked {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        tools(ui, ed, session, 21.0);
                    });
                } else {
                    tools(ui, ed, session, 30.0);
                }
            });
        });
    });
    response.response.rect
}

fn swatches(ui: &mut Ui, ed: &mut Editor, session: &mut Session, rows: &Rows) {
    let theme = ed.theme();
    let active = ed.active_swatch(session);
    let swatches = session.doc().palette.swatches.clone();
    let memory = Id::unique("all colors");
    let is_open = rows.has_more && ui.data(|d| d.get_temp::<bool>(memory)).unwrap_or_default();
    let mut shown: Vec<u16> = (0..swatches.len() as u16).collect();
    if rows.has_more && !is_open {
        shown.truncate(rows.per_row * rows.count);
        // The active color is always in sight.
        if let Some(last) = shown.last_mut().filter(|last| active > **last) {
            *last = active;
        }
    }
    let count = shown.len().div_ceil(rows.per_row).min(MOST_ROWS);
    let height = count as f32 * (SIZE + GAP) - GAP;
    ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        ui.spacing_mut().interact_size.y = SIZE;
        ui.vertical(|ui| {
            for row in shown.chunks(rows.per_row) {
                ui.horizontal(|ui| {
                    for &index in row {
                        let swatch = &swatches[usize::from(index)];
                        if swatch_button(ui, &theme, swatch, SIZE, active == index).clicked() {
                            choose(ed, session, index);
                        }
                    }
                });
            }
        });
    });
    if rows.has_more {
        let icon = if is_open { Icon::Down } else { Icon::Up };
        if icon_button(ui, &theme, icon, ed.i18n().t("palette.all"), is_open).clicked() {
            ui.data_mut(|d| d.insert_temp(memory, !is_open));
        }
    }
}

/// Buttons for ready-made palettes, changing a color and adding one.
fn tools(ui: &mut Ui, ed: &mut Editor, session: &mut Session, size: f32) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let active = ed.active_swatch(session);
    let button = |ui: &mut Ui, icon, name| sized_icon_button(ui, &theme, icon, i18n.t(name), false, size);
    let presets = button(ui, Icon::Palette, "palette.preset");
    Popup::menu(&presets).show(|ui| {
        for preset in Palette::presets() {
            if ui.button(preset.name.get(i18n.0)).clicked() {
                ed.act(Action::Preset(&preset.id));
            }
        }
    });
    let edit = button(ui, Icon::Pencil, "palette.edit");
    Popup::from_toggle_button_response(&edit).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(230.0);
        swatch_fields(ui, ed, session, active);
    });
    let has_space = session.doc().palette.swatches.len() < MAX_SWATCHES;
    if ui.add_enabled_ui(has_space, |ui| button(ui, Icon::Plus, "palette.add")).inner.clicked() {
        add_color(ed, session);
    }
}
/// Adds a copy of the active color and selects it.
pub fn add_color(ed: &mut Editor, session: &mut Session) {
    let active = ed.active_swatch(session);
    let result = session.edit(|doc| {
        let mut copy = doc.palette.get(active).clone();
        copy.name = free_name(&doc.palette);
        doc.palette.swatches.push(copy);
        Ok(doc.palette.swatches.len() as u16 - 1)
    });
    if let Some(index) = ed.report(result) {
        ed.swatch = index;
    }
}

fn free_name(palette: &Palette) -> String {
    let taken = |name: &String| palette.find(name).is_some();
    (1..).map(|i| format!("color{i}")).find(|n| !taken(n)).unwrap_or_default()
}

/// A click on a color applies it to whatever is selected. With the paint tool it only
/// changes the brush, and so it does while painting on an object.
pub fn choose(ed: &mut Editor, session: &mut Session, swatch: u16) {
    ed.swatch = swatch;
    if let Some(painting) = &mut ed.painting {
        painting.color = session.doc().palette.get(swatch).color;
        return;
    }
    if matches!(ed.tool, Tool::Paint | Tool::Pick | Tool::Canvas) {
        return;
    }
    if let Some(edit) = &mut ed.mesh_edit {
        if !edit.faces.is_empty() {
            let faces = edit.faces.iter().copied().collect();
            let result = edit.run(session, polyonga_core::geometry::MeshOp::PaintFaces { faces, swatch });
            ed.report(result);
        }
        return;
    }
    let ids: Vec<_> = {
        let doc = session.doc();
        let shapes = session.selection.iter().filter(|&&id| doc.get(id).is_some_and(|o| !o.is_group()));
        shapes.copied().collect()
    };
    if ids.is_empty() {
        // A group has no color of its own.
        if !session.selection.is_empty() {
            let text = ed.i18n().t("palette.group");
            ed.toasts.info(text);
        }
        return;
    }
    let result = session.edit(|doc| ids.iter().try_for_each(|&id| doc.get_mut(id).map(|o| o.recolor(vec![swatch]))));
    ed.report(result);
}

/// Color and surface of a palette entry.
pub fn swatch_fields(ui: &mut Ui, ed: &mut Editor, session: &mut Session, index: u16) {
    let i18n = ed.i18n();
    let mut swatch = session.doc().palette.get(index).clone();
    let before = swatch.clone();
    // The color field is square; in a small window it would push everything else away.
    let tallest = ui.ctx().content_rect().height() * 0.31;
    let mut color = color32(swatch.color);
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = ui.available_width().min(tallest);
        // Its row of numbers is wider than a small panel otherwise.
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding.x = 4.0;
        egui::color_picker::color_picker_color32(ui, &mut color, egui::color_picker::Alpha::Opaque);
    });
    swatch.color = Rgb([color.r(), color.g(), color.b()]);
    let mut finish = swatch.finish();
    let names = Finish::ALL.map(|f| (Some(f), i18n.sub("finish", f.id())));
    tabs(ui, &ed.theme(), &mut finish, &names);
    if let Some(finish) = finish.filter(|_| finish != swatch.finish()) {
        swatch.set_finish(finish);
    }
    let mut percent = (swatch.opacity * 100.0).round() as u32;
    if slider(ui, i18n.t("palette.opacity"), &mut percent, 5..=100) {
        swatch.opacity = percent as f32 / 100.0;
    }
    slider(ui, i18n.t("palette.metallic"), &mut swatch.metallic, 0.0..=1.0);
    slider(ui, i18n.t("palette.roughness"), &mut swatch.roughness, 0.0..=1.0);
    slider(ui, i18n.t("palette.glow"), &mut swatch.emissive, 0.0..=4.0);
    if swatch != before {
        let result = session.edit(|doc| {
            doc.palette.swatches[index as usize] = swatch;
            Ok(())
        });
        ed.report(result);
    }
}
