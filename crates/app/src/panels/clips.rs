//! List of the clips of a skeleton.

use super::pose_panel;
use super::rig_panel::{command, pair};
use crate::actions::{Action, AnimAction};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::timeline::seconds;
use crate::widgets::{card, small_icon_button, title};
use eframe::egui::{Align2, Color32, FontId, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2};
use polyonga_core::Session;

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some((_, rig)) = ed.rig_target(session) else {
        // A short text would make the panel narrow for good.
        ui.set_min_width(ui.available_width());
        ui.weak(i18n.t("rig.no_bones"));
        return;
    };
    let current = ed.chosen_clip(session).map(|(_, _, clip)| clip.name.clone());
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for (i, clip) in rig.clips().iter().enumerate() {
            let is_current = current.as_ref() == Some(&clip.name);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let size = vec2(ui.available_width() - 48.0, 28.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_current, &clip.name));
                let fill = match (is_current, response.hovered()) {
                    (true, _) => theme.tint,
                    (false, true) => theme.raised,
                    (false, false) => Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(rect, 5.0, fill);
                let time = seconds(ed, clip.seconds());
                let font = FontId::proportional(11.0);
                let time = ui.painter().text(
                    rect.right_center() - vec2(8.0, 0.0),
                    Align2::RIGHT_CENTER,
                    time,
                    font,
                    theme.weak,
                );
                let name = rect.with_max_x(time.left() - 6.0);
                let place = pos2(name.left() + 8.0, name.center().y);
                let font = FontId::proportional(13.5);
                ui.painter_at(name).text(place, Align2::LEFT_CENTER, &clip.name, font, theme.text);
                if response.clicked() {
                    ed.act(Action::Animate(AnimAction::Choose(i)));
                }
                let tip = |key: &str| format!("{}: {}", i18n.t(key), clip.name);
                if small_icon_button(ui, &theme, Icon::Copy, &tip("anim.copy_clip")).clicked() {
                    ed.act(Action::Animate(AnimAction::Duplicate(i)));
                }
                if small_icon_button(ui, &theme, Icon::Trash, &tip("anim.delete_clip")).clicked() {
                    ed.act(Action::Animate(AnimAction::Remove(i)));
                }
            });
        }
        if !rig.clips().is_empty() {
            ui.add_space(4.0);
            command(ui, ed, session, "anim.add");
            ui.add_space(6.0);
        }
        ui.spacing_mut().item_spacing.y = 6.0;
        if rig.is_person() {
            card(ui, &theme, |ui| {
                ui.label(title(i18n.t("anim.starters")));
                pair(ui, ed, session, ["anim.idle", "anim.walk"]);
                pair(ui, ed, session, ["anim.run", "anim.jump"]);
            });
        }
        if !rig.clips().is_empty() {
            pose_panel::show(ui, ed, session, &rig);
        }
    });
}
