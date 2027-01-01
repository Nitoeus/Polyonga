use crate::editor::Editor;
use crate::widgets::fold;
use eframe::egui::Ui;

/// Title of a group of settings that can be closed. Returns whether it is open, which is
/// remembered for the next start.
pub fn heading(ui: &mut Ui, ed: &mut Editor, key: &str) -> bool {
    let is_open = !ed.settings.closed.contains(key);
    let mut title = fold(ui, &ed.theme(), ed.i18n().t(key), is_open);
    if let Some(tip) = ed.i18n().tip(key) {
        title = title.on_hover_text(tip);
    }
    if title.clicked() {
        if is_open {
            ed.settings.closed.insert(key.into());
        } else {
            ed.settings.closed.remove(key);
        }
    }
    is_open
}

/// The same for things that are needed rarely, so they are closed at first.
pub fn extra(ui: &mut Ui, ed: &mut Editor, key: &str) -> bool {
    let is_open = ed.settings.opened.contains(key);
    if fold(ui, &ed.theme(), ed.i18n().t(key), is_open).clicked() {
        if is_open {
            ed.settings.opened.remove(key);
        } else {
            ed.settings.opened.insert(key.into());
        }
    }
    is_open
}
