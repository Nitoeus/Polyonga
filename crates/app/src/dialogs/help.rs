use super::buttons;
use crate::editor::Editor;
use crate::system::open_url;
use crate::updater::page;
use crate::widgets::{card, title};
use eframe::egui::{self, Align, Layout, RichText, Ui};
pub fn show(ui: &mut Ui, ed: &mut Editor) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.heading(i18n.t("action.help"));
    ui.add_space(4.0);
    let mouse = [
        ("help.menu", "help.menu_key"),
        ("help.orbit", "help.orbit_key"),
        ("help.fly", "help.fly_key"),
        ("help.pan", "help.pan_key"),
        ("help.zoom", "help.zoom_key"),
        ("help.select", "help.select_key"),
        ("help.inside", "help.inside_key"),
        ("help.free", "help.free_key"),
        ("help.typing", "help.typing_key"),
    ];
    let keys = [
        ("action.search", "Ctrl K"),
        ("help.tools", "Q W E R B"),
        ("view.frame", "F"),
        ("view.alone", "S"),
        ("help.choose", ". , U"),
        ("action.edit_mesh", "Tab"),
        ("help.elements", "1 2 3"),
        ("action.measure", "M"),
        ("mesh.extrude", "X"),
        ("mesh.inset", "I"),
        ("mesh.bevel", "V"),
        ("action.hole", "H"),
        ("mesh.measured_cut", "C"),
        ("action.scatter", "Y"),
        ("action.along", "P"),
        ("mesh.slide", "G"),
        ("help.turn_part", "R"),
        ("help.brush", "[ ]"),
        ("help.nudge", i18n.t("help.nudge_key")),
        ("help.walk", i18n.t("help.nudge_key")),
        ("help.views", "1 3 7"),
        ("view.orthographic", "5"),
        ("action.copy", "Ctrl C"),
        ("action.paste", "Ctrl V"),
        ("action.duplicate", "Ctrl D"),
        ("action.duplicate_linked", "Ctrl Shift D"),
        ("action.repeat", "Ctrl R"),
        ("look.copy", "Ctrl Shift C"),
        ("look.paste", "Ctrl Shift V"),
        ("action.group", "Ctrl G"),
        ("action.undo", "Ctrl Z"),
    ];
    let height = ui.ctx().content_rect().height() - 190.0;
    egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("help.mouse")));
            for (what, how) in mouse {
                line(ui, i18n.t(what), |ui| {
                    ui.label(i18n.t(how));
                });
            }
        });
        card(ui, &theme, |ui| {
            ui.label(title(i18n.t("help.keyboard")));
            for (what, how) in keys {
                line(ui, i18n.t(what), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for key in how.split(' ').rev() {
                        let cap = egui::Frame::new().fill(theme.field).corner_radius(5);
                        cap.inner_margin(egui::Margin::symmetric(7, 2)).show(ui, |ui| ui.label(key));
                    }
                });
            }
        });
    });
    about(ui, ed);
    buttons(ui, &theme, i18n.t("action.close"), &[]).is_none()
}

/// What something does on the left, how to do it on the right.
fn line(ui: &mut Ui, what: &str, how: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(what).weak());
        ui.with_layout(Layout::right_to_left(Align::Center), how);
    });
}

fn about(ui: &mut Ui, ed: &mut Editor) {
    let i18n = ed.i18n();
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Polyonga {}", env!("CARGO_PKG_VERSION"))).small().weak());
        let guide = if i18n.0 == polyonga_core::Lang::Tr { "guide.tr.md" } else { "guide.md" };
        for (text, path) in [
            ("GitHub", String::new()),
            (i18n.t("about.guide"), format!("/blob/main/docs/{guide}")),
            (i18n.t("about.license"), "/blob/main/LICENSE".to_owned()),
        ] {
            if ui.link(RichText::new(text).small()).clicked() {
                ed.report(open_url(&page(&path)));
            }
        }
    });
}
