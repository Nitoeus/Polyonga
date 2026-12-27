use crate::editor::{Editor, Tool};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::widgets::{icon_button, number};
use eframe::egui::{
    self, Align2, Area, Color32, Context, Id, Order, Popup, PopupCloseBehavior, Rect, Response, Role, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2,
};
use polyonga_core::palette::{MAX_SWATCHES, Rgb};
use polyonga_core::{Palette, Session, Swatch};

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
    ui.painter().rect_filled(grown, if selected { 3.0 } else { 6.0 }, color32(swatch.color));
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

/// Colors of the project, floating over the 3D view. Returns the covered area.
pub fn show(ctx: &Context, ed: &mut Editor, session: &mut Session, view: Rect) -> Rect {
    let theme = ed.theme();
    let area = Area::new(Id::unique("palette")).order(Order::Middle).constrain_to(view);
    let area = area.pivot(Align2::CENTER_BOTTOM).fixed_pos(view.center_bottom() - vec2(0.0, 12.0));
    let response = area.show(ctx, |ui| {
        theme.float_frame().inner_margin(8).show(ui, |ui| {
            ui.horizontal(|ui| {
                swatches(ui, ed, session, view.width() - 24.0 - 16.0 - 4.0 * 32.0);
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                tools(ui, ed, session);
            });
        });
    });
    response.response.rect
}

/// Two even rows, or more with a scroll bar when there is little space.
fn swatches(ui: &mut Ui, ed: &mut Editor, session: &mut Session, width: f32) {
    const SIZE: f32 = 22.0;
    const STEP: f32 = SIZE + 4.0;
    let theme = ed.theme();
    let active = ed.active_swatch(session);
    let swatches = session.doc().palette.swatches.clone();
    let fitting = ((width / STEP) as usize).max(4);
    let per_row = swatches.len().div_ceil(2).max(8).min(fitting);
    let memory = Id::unique("all colors");
    let all = ui.data(|d| d.get_temp::<bool>(memory)).unwrap_or_default();
    let has_more = swatches.len() > 2 * per_row;
    let rows = if all && has_more { swatches.len().div_ceil(per_row).min(8) } else { 2 };
    let height = rows as f32 * STEP - 4.0;
    ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        ui.spacing_mut().interact_size.y = SIZE;
        ui.vertical(|ui| {
            for (row, colors) in swatches.chunks(per_row).enumerate() {
                ui.horizontal(|ui| {
                    for (column, swatch) in colors.iter().enumerate() {
                        let index = (row * per_row + column) as u16;
                        if swatch_button(ui, &theme, swatch, SIZE, active == index).clicked() {
                            ed.swatch = index;
                            color_selection(ed, session, index);
                        }
                    }
                });
            }
        });
    });
    if has_more {
        let icon = if all { Icon::Down } else { Icon::Up };
        if icon_button(ui, &theme, icon, ed.i18n().t("palette.all"), false).clicked() {
            ui.data_mut(|d| d.insert_temp(memory, !all));
        }
    }
}

fn tools(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let active = ed.active_swatch(session);
    let presets = icon_button(ui, &theme, Icon::Palette, i18n.t("palette.preset"), false);
    Popup::menu(&presets).show(|ui| {
        for preset in Palette::presets() {
            if ui.button(preset.name.get(i18n.0)).clicked() {
                let result = session.edit(|doc| doc.palette.apply_preset(&preset.id));
                ed.report(result);
            }
        }
    });
    let edit = icon_button(ui, &theme, Icon::Pencil, i18n.t("palette.edit"), false);
    Popup::from_toggle_button_response(&edit)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| edit_swatch(ui, ed, session, active));
    let has_space = session.doc().palette.swatches.len() < MAX_SWATCHES;
    let add = ui.add_enabled_ui(has_space, |ui| icon_button(ui, &theme, Icon::Plus, i18n.t("palette.add"), false));
    if add.inner.clicked() {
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
}
fn free_name(palette: &Palette) -> String {
    let taken = |name: &String| palette.find(name).is_some();
    (1..).map(|i| format!("color{i}")).find(|n| !taken(n)).unwrap_or_default()
}

/// A click on a color applies it to whatever is selected. With the paint tool it only
/// changes the brush.
fn color_selection(ed: &mut Editor, session: &mut Session, swatch: u16) {
    if ed.tool == Tool::Paint {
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
        return;
    }
    let result = session.edit(|doc| ids.iter().try_for_each(|&id| doc.get_mut(id).map(|o| o.recolor(vec![swatch]))));
    ed.report(result);
}

fn edit_swatch(ui: &mut Ui, ed: &mut Editor, session: &mut Session, index: u16) {
    let i18n = ed.i18n();
    let mut swatch = session.doc().palette.get(index).clone();
    let before = swatch.clone();
    ui.set_width(230.0);
    let mut color = color32(swatch.color);
    egui::color_picker::color_picker_color32(ui, &mut color, egui::color_picker::Alpha::Opaque);
    swatch.color = Rgb([color.r(), color.g(), color.b()]);
    number(ui, i18n.t("palette.metallic"), &mut swatch.metallic, 0.01, 0.0..=1.0);
    number(ui, i18n.t("palette.roughness"), &mut swatch.roughness, 0.01, 0.0..=1.0);
    number(ui, i18n.t("palette.glow"), &mut swatch.emissive, 0.01, 0.0..=4.0);
    if swatch != before {
        let result = session.edit(|doc| {
            doc.palette.swatches[index as usize] = swatch;
            Ok(())
        });
        ed.report(result);
    }
}
