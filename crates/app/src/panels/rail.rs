use crate::editor::{Editor, LeftTab};
use crate::icons::Icon;
use crate::widgets::labeled_icon_button;
use eframe::egui::Ui;

/// Column of buttons that choose what the left panel shows.
pub fn show(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.spacing_mut().item_spacing.y = 8.0;
    for (tab, icon, name) in [
        (LeftTab::Parts, Icon::Parts, "tab.parts"),
        (LeftTab::Shapes, Icon::Shape, "tab.shapes"),
        (LeftTab::Scene, Icon::Scene, "tab.scene"),
        (LeftTab::Chat, Icon::Sparkle, "tab.chat"),
    ] {
        let selected = ed.left_tab == tab;
        if labeled_icon_button(ui, &theme, icon, i18n.t(name), i18n.t(tab.title()), selected).clicked() {
            ed.left_tab = tab;
        }
    }
}
