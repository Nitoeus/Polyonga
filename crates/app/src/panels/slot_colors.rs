use super::palette::swatch_button;
use super::section::heading;
use crate::editor::Editor;
use eframe::egui::{Align, Label, Layout, Popup, Rect, RichText, Sense, Ui, UiBuilder, vec2};
use polyonga_core::geometry::Shape;
use polyonga_core::{Object, Session};

/// Colors of the selected shape, each with the name of its place.
pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, object: &mut Object) {
    let i18n = ed.i18n();
    let Some(shape) = &object.shape else { return };
    if !heading(ui, ed, "prop.colors") {
        return;
    }
    // Meshes made from other shapes can have any number of colors, which have no names.
    if matches!(shape, Shape::Mesh(_)) && object.colors.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for slot in 0..object.colors.len() {
                color(ui, ed, session, object, slot);
            }
        });
        return;
    }
    let slots = shape.slots().to_vec();
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
    for (line, names) in slots.chunks(2).enumerate() {
        ui.horizontal(|ui| {
            for (column, name) in names.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
                let cell = Rect::from_min_size(rect.min, rect.size());
                let layout = Layout::left_to_right(Align::Center);
                let mut ui = ui.new_child(UiBuilder::new().max_rect(cell).layout(layout));
                color(&mut ui, ed, session, object, line * 2 + column);
                ui.add(Label::new(RichText::new(i18n.sub("slot", name)).weak()).truncate());
            }
        });
    }
}

/// Color of one slot, with the palette as a menu.
fn color(ui: &mut Ui, ed: &Editor, session: &Session, object: &mut Object, slot: usize) {
    let theme = ed.theme();
    let palette = &session.doc().palette;
    let current = object.swatch(slot as u16);
    let response = swatch_button(ui, &theme, palette.get(current), 24.0, false);
    Popup::menu(&response).show(|ui| {
        ui.set_max_width(228.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (i, swatch) in palette.swatches.iter().enumerate() {
                if swatch_button(ui, &theme, swatch, 24.0, i == current as usize).clicked() {
                    object.set_slot_color(slot, i as u16);
                    ui.close();
                }
            }
        });
    });
}
