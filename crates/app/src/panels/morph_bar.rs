use crate::actions::Action;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::morphing::{MorphAction, edited};
use crate::theme::bold;
use crate::widgets::{accent_button, icon_button};
use eframe::egui::{Align2, Area, Context, Id, Order, Rect, RichText, vec2};
use polyonga_core::Session;

/// Tells that changes only belong to one shape key, and ends that. Offers both ways to change it.
pub fn show(ctx: &Context, ed: &mut Editor, session: &Session, area: Rect) {
    let Some(object) = edited(session).and_then(|id| session.doc().get(id)) else { return };
    let Some(name) = object.active_morph() else { return };
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let place = Area::new(Id::unique("shape key")).order(Order::Middle).pivot(Align2::CENTER_TOP).constrain_to(area);
    place.fixed_pos(area.center_top() + vec2(0.0, 4.0)).show(ctx, |ui| {
        theme.float_frame().inner_margin(6).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), eframe::egui::Sense::hover());
                Icon::Smile.paint_centered(ui.painter(), rect, 18.0, theme.accent);
                let name: String = name.chars().take(24).collect();
                ui.label(RichText::new(name).font(bold(13.5)));
                if area.width() > 420.0 {
                    ui.label(RichText::new(i18n.t("morph.editing")).small().weak());
                }
                let tools = [
                    (Icon::Vertex, "action.edit_points", ed.mesh_edit.is_some(), Action::ToggleMeshEdit),
                    (Icon::Inflate, "action.sculpt", ed.sculpt.is_some(), Action::ToggleSculpt),
                ];
                for (icon, text, is_on, action) in tools {
                    if icon_button(ui, &theme, icon, i18n.t(text), is_on).clicked() {
                        ed.act(action);
                    }
                }
                if ui.add(accent_button(&theme, i18n.t("morph.finish"))).clicked() {
                    ed.act(Action::Morph(MorphAction::Finish));
                }
            });
        });
    });
}
