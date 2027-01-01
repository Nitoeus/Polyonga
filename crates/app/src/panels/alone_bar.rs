use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::icon_chip;
use eframe::egui::{Align2, Area, Context, Id, Order, Rect, vec2};

/// Tells that a part of the model is hidden, and brings it back.
pub fn show(ctx: &Context, ed: &mut Editor, view: Rect) {
    if ed.alone.is_none() {
        return;
    }
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let area = Area::new(Id::unique("alone")).order(Order::Middle).pivot(Align2::LEFT_BOTTOM).constrain_to(view);
    area.fixed_pos(view.left_bottom() + vec2(12.0, 0.0)).show(ctx, |ui| {
        let button = icon_chip(ui, &theme, Icon::Alone, theme.accent, i18n.t("view.show_all"));
        if button.on_hover_text(i18n.t("view.show_all_tip")).clicked() {
            ed.act(Action::ToggleAlone);
        }
    });
}
