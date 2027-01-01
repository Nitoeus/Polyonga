//! Settings of a written text.

use crate::editor::Editor;
use crate::files::FileTask;
use crate::widgets::{name, number, slider, text_area};
use eframe::egui::{ComboBox, RichText, Ui};
use polyonga_core::ObjectId;
use polyonga_core::geometry::shape::Text;
use polyonga_core::writing::{MOST_DETAIL, installed};
use std::path::Path;

pub fn show(ui: &mut Ui, ed: &mut Editor, id: ObjectId, text: &mut Text) {
    let i18n = ed.i18n();
    text_area(ui, i18n.t("param.text"), &mut text.text, 2);
    font(ui, ed, id, &mut text.font);
    number(ui, i18n.t("param.height"), &mut text.height, 0.01, 0.001..=1000.0);
    number(ui, i18n.t("param.thickness"), &mut text.depth, 0.01, 0.001..=1000.0);
    slider(ui, i18n.t("param.rounds"), &mut text.detail, 1..=MOST_DETAIL);
}

fn font(ui: &mut Ui, ed: &mut Editor, id: ObjectId, font: &mut String) {
    let i18n = ed.i18n();
    let usual = installed().first().copied().unwrap_or(i18n.t("param.no_font"));
    // A font from a file is shown without its folder.
    let shown = match font.as_str() {
        "" => usual.to_owned(),
        path if Path::new(path).is_absolute() => {
            Path::new(path).file_stem().unwrap_or_default().to_string_lossy().into_owned()
        }
        name => name.to_owned(),
    };
    ui.label(RichText::new(i18n.t("param.font")).weak());
    let list = ComboBox::from_id_salt("font").selected_text(shown.as_str()).width(ui.available_width()).truncate();
    let list = list.height(440.0).show_ui(ui, |ui| {
        for &known in installed() {
            if ui.selectable_label(shown == known, known).clicked() {
                *font = known.to_owned();
            }
        }
        ui.separator();
        if ui.button(i18n.t("param.font_file")).clicked() {
            ed.files.push(FileTask::Font(id));
            ui.close();
        }
    });
    name(ui, &list.response, i18n.t("param.font"));
}
