//! Settings of the tool that opens doors and windows.

use crate::actions::Action;
use crate::commands::Command;
use crate::editor::Editor;
use crate::icons::Icon;
use crate::widgets::{about_tool, caption, card, check, number, tabs, tile, title, wide_button};
use eframe::egui::{Ui, vec2};
use polyonga_core::HoleKind;
use std::ops::RangeInclusive;

const LENGTH: RangeInclusive<f32> = 0.01..=1000.0;
/// Depth to begin with when it should not go through.
const NICHE: f32 = 0.1;

pub fn show(ui: &mut Ui, ed: &mut Editor) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let Some(tool) = &mut ed.hole else { return };
    let command = Command::get("action.hole");
    let mut is_cancelled = false;
    card(ui, &theme, |ui| {
        about_tool(ui, &theme, command.id, command.icon, command.name(i18n), command.about(i18n));
        ui.add_space(4.0);
        let size = vec2(((ui.available_width() - 4.0) / 2.0).floor(), 54.0);
        for pair in HoleKind::ALL.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for &kind in pair {
                    let name = i18n.sub("hole", kind.id());
                    if tile(ui, &theme, Icon::Hole(kind), [name, name], tool.hole().kind == kind, size).clicked() {
                        tool.set_kind(kind);
                    }
                }
            });
        }

        ui.add_space(4.0);
        let mut hole = tool.hole();
        let mut changed = false;
        if hole.kind == HoleKind::Round {
            changed |= number(ui, i18n.t("hole.diameter"), &mut hole.width, 0.01, LENGTH);
        } else {
            changed |= number(ui, i18n.t("hole.width"), &mut hole.width, 0.01, LENGTH);
            changed |= number(ui, i18n.t("hole.height"), &mut hole.height, 0.01, LENGTH);
        }

        ui.add_space(4.0);
        let mut is_fixed = hole.lift.is_some();
        if check(ui, &theme, &mut is_fixed, i18n.t("hole.fixed")).changed() {
            hole.lift = is_fixed.then_some(0.0);
            changed = true;
        }
        if let Some(lift) = &mut hole.lift {
            changed |= number(ui, i18n.t("hole.lift"), lift, 0.01, 0.0..=1000.0);
        }

        ui.add_space(4.0);
        ui.label(title(i18n.t("hole.depth")));
        let mut is_through = hole.depth.is_none();
        tabs(ui, &theme, &mut is_through, &[(true, i18n.t("hole.through")), (false, i18n.t("hole.niche"))]);
        if is_through != hole.depth.is_none() {
            hole.depth = (!is_through).then_some(NICHE);
            changed = true;
        }
        if let Some(depth) = &mut hole.depth {
            changed |= number(ui, i18n.t("hole.meters"), depth, 0.01, LENGTH);
        }
        if changed {
            tool.change(hole);
        }

        ui.add_space(4.0);
        caption(ui, i18n.t("hole.later"));
        if tool.is_open() {
            ui.colored_label(theme.danger, i18n.t("hole.open"));
        }
        is_cancelled = wide_button(ui, i18n.t("action.cancel")).clicked();
    });
    if is_cancelled {
        ed.act(Action::ToggleHole);
    }
}
