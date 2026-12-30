use crate::editor::Editor;
use crate::hints::hint;
use crate::workspace::Workspace;
use eframe::egui::{Align, Label, Layout, RichText, Ui};
use polyonga_core::Session;

/// Line at the bottom of the window: what the mouse does, and what the numbers of the scene are.
pub fn show(ui: &mut Ui, ed: &Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let small = |text: String| Label::new(RichText::new(text).small().color(theme.weak)).truncate();
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        // Small windows need the room for the hint.
        if ui.available_width() > 900.0 {
            if ed.workspace == Workspace::Model && ed.settings.snap && ed.settings.snap_to.grid {
                ui.add(small(format!("{}: {} m", i18n.t("snap.grid"), ed.settings.grid)));
            }
            let numbers =
                [("status.selected", session.selection.len()), ("status.objects", session.doc().objects().len())];
            for (key, count) in numbers {
                ui.add(small(format!("{}: {}", i18n.t(key), i18n.number(count))));
            }
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(small(i18n.t(hint(ui, ed, session)).to_owned()));
        });
    });
}
