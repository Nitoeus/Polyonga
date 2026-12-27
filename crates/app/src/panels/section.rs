use crate::editor::Editor;
use crate::widgets::fold;
use eframe::egui::Ui;

/// Title of a group of settings that can be closed. Returns whether it is open, which is
/// remembered for the next start.
pub fn heading(ui: &mut Ui, ed: &mut Editor, key: &str) -> bool {
    let is_open = !ed.settings.closed.contains(key);
    if fold(ui, &ed.theme(), ed.i18n().t(key), is_open).clicked() {
        if is_open {
            ed.settings.closed.insert(key.into());
        } else {
            ed.settings.closed.remove(key);
        }
    }
    is_open
}
