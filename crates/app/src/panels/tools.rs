use crate::actions::Action;
use crate::editor::{Editor, Tool};
use crate::icons::Icon;
use crate::widgets::{icon_button, name};
use eframe::egui::{Align2, Area, ComboBox, Context, Id, Order, Rect, vec2};

/// Tools and snapping, floating over the 3D view.
pub fn show(ctx: &Context, ed: &mut Editor, view: Rect) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let is_narrow = view.width() < 330.0;
    let area = Area::new(Id::unique("tools")).order(Order::Middle).constrain_to(view);
    area.pivot(Align2::CENTER_TOP).fixed_pos(view.center_top() + vec2(0.0, 12.0)).show(ctx, |ui| {
        theme.float_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = if is_narrow { 1.0 } else { 4.0 };
                let icons = [Icon::Select, Icon::Move, Icon::Rotate, Icon::Scale, Icon::Paint];
                let names = ["tool.select", "tool.move", "tool.rotate", "tool.scale", "tool.paint"];
                for ((tool, icon), name) in Tool::ALL.into_iter().zip(icons).zip(names) {
                    if icon_button(ui, &theme, icon, i18n.t(name), ed.tool == tool).clicked() {
                        ed.act(Action::SetTool(tool));
                    }
                }
                ui.add_space(if is_narrow { 2.0 } else { 10.0 });
                let tip = format!("{} ({} m, {}°)", i18n.t("tool.snap"), ed.settings.grid, ed.settings.angle);
                if icon_button(ui, &theme, Icon::Magnet, &tip, ed.settings.snap).clicked() {
                    ed.settings.snap = !ed.settings.snap;
                }
                let steps = ComboBox::from_id_salt("grid step").selected_text(format!("{} m", ed.settings.grid));
                let list = steps.width(if is_narrow { 56.0 } else { 76.0 }).show_ui(ui, |ui| {
                    for step in [0.05, 0.1, 0.25, 0.5, 1.0] {
                        if ui.selectable_label(ed.settings.grid == step, format!("{step} m")).clicked() {
                            ed.settings.grid = step;
                            ed.settings.snap = true;
                        }
                    }
                });
                name(ui, &list.response, i18n.t("settings.grid"));
            });
        });
    });
}
