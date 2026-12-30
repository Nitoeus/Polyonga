use crate::editor::{Editor, LeftTab};
use crate::icons::Icon;
use crate::widgets::tile;
use eframe::egui::{Ui, vec2};

/// Row of buttons that choose what the left panel shows.
pub fn show(ui: &mut Ui, ed: &mut Editor) {
    let tabs = ed.workspace.tabs();
    let gap = 4.0;
    let width = (ui.available_width() - gap * (tabs.len() as f32 - 1.0)) / tabs.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for &tab in tabs {
            tab_button(ui, ed, tab, width);
        }
    });
    ui.add_space(4.0);
}

fn tab_button(ui: &mut Ui, ed: &mut Editor, tab: LeftTab, width: f32) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let (icon, name) = match tab {
        LeftTab::Add => (Icon::Parts, "tab.add"),
        LeftTab::Scene => (Icon::Scene, "tab.scene"),
        LeftTab::Chat => (Icon::Sparkle, "tab.chat"),
        LeftTab::Colors => (Icon::Palette, "tab.colors"),
        LeftTab::Bones => (Icon::Bone, "tab.bones"),
        LeftTab::Clips => (Icon::Clip, "tab.clips"),
    };
    let selected = ed.left_tab == tab;
    if tile(ui, &theme, icon, [i18n.t(name), i18n.t(tab.title())], selected, vec2(width, 48.0)).clicked() {
        ed.left_tab = tab;
    }
}
