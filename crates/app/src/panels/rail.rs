use crate::editor::{Editor, LeftTab};
use crate::icons::Icon;
use crate::widgets::sized_icon_button;
use eframe::egui::Ui;

/// Column of icons that choose what the left panel shows.
pub fn show(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.spacing_mut().item_spacing.y = 8.0;
    for (tab, icon) in [
        (LeftTab::Parts, Icon::Parts),
        (LeftTab::Shapes, Icon::Shape),
        (LeftTab::Scene, Icon::Scene),
        (LeftTab::Chat, Icon::Sparkle),
    ] {
        if sized_icon_button(ui, &theme, icon, i18n.t(tab.title()), ed.left_tab == tab, 36.0).clicked() {
            ed.left_tab = tab;
        }
    }
}
