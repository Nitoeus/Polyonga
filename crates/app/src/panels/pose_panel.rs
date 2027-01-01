//! Poses that were saved with the skeleton.

use super::rig_panel::command;
use crate::actions::{Action, RigAction, free_name};
use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::{caption, card, small_icon_button, text_field, title, wide_button};
use eframe::egui::{Align, Button, Layout, RichText, Ui, vec2};
use polyonga_core::{Rig, Session};

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &Session, rig: &Rig) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    // Undo can take the pose away that was used last.
    let is_known = |name: &String| rig.poses().iter().any(|p| p.name == *name);
    ed.rigging.pose.take_if(|name| !is_known(name));
    card(ui, &theme, |ui| {
        ui.label(title(i18n.t("rig.poses")));
        caption(ui, i18n.t("tip.rig.poses"));
        for (i, pose) in rig.poses().iter().enumerate() {
            let is_current = ed.rigging.pose.as_ref() == Some(&pose.name);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let fill = if is_current { theme.tint } else { theme.raised };
                let button = Button::new(RichText::new(&pose.name).color(theme.text)).fill(fill).truncate();
                let layout = Layout::left_to_right(Align::Center).with_main_justify(true).with_main_align(Align::Min);
                let size = vec2(ui.available_width() - 48.0, 24.0);
                let apply = ui.allocate_ui_with_layout(size, layout, |ui| ui.add(button)).inner;
                if apply.on_hover_text(i18n.t("rig.apply_pose")).clicked() {
                    ed.act(Action::Rig(RigAction::ApplyPose(i, false)));
                }
                let tip = |key: &str| format!("{}: {}", i18n.t(key), pose.name);
                if small_icon_button(ui, &theme, Icon::Symmetry, &tip("rig.apply_mirrored")).clicked() {
                    ed.act(Action::Rig(RigAction::ApplyPose(i, true)));
                }
                if small_icon_button(ui, &theme, Icon::Trash, &tip("rig.delete_pose")).clicked() {
                    ed.act(Action::Rig(RigAction::DeletePose(i)));
                }
            });
        }
        let hint = free_name(rig, i18n.t("rig.pose"));
        text_field(ui, i18n.t("rig.pose_name"), &mut ed.rigging.pose_name, &hint);
        command(ui, ed, session, "rig.save_pose");
        let typed = ed.rigging.pose_name.trim();
        if ed.rigging.pose.as_ref().is_some_and(|name| name != typed) && !typed.is_empty() {
            let is_free = rig.poses().iter().all(|p| p.name != typed);
            if ui.add_enabled_ui(is_free, |ui| wide_button(ui, i18n.t("rig.rename_pose"))).inner.clicked() {
                ed.act(Action::Rig(RigAction::RenamePose));
            }
        }
    });
}
